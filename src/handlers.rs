use std::collections::HashMap;
use std::fmt;

use anyhow::anyhow;
use argon2::password_hash::{PasswordHasher, PasswordVerifier, SaltString};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect},
    Json,
};
use chrono::{Duration, NaiveDate, Utc};
use oauth2::basic::BasicClient;
use reqwest::Client;
use serde::Deserialize;
use sqlx::PgPool;
use tower_sessions::Session;
use uuid::Uuid;

use crate::config::AppConfig;
use crate::google;
use crate::models::{
    AdminLoginRequest, AdminLoginResponse, AssignRotationRequest, CalendarSyncResponse,
    CreateMemberRequest, CreateTeamRequest, GenerateRotationsRequest, GenerateRotationsResponse,
    Member, RotationView, SwapRotationRequest, Team, UpdateTeamRequest, User,
};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: AppConfig,
    pub google_oauth: Option<BasicClient>,
    pub http: Client,
}

#[derive(Debug)]
pub enum AppError {
    Unauthorized,
    BadRequest(String),
    Internal(anyhow::Error),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Unauthorized => write!(f, "Unauthorized"),
            AppError::BadRequest(message) => write!(f, "{message}"),
            AppError::Internal(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for AppError {}

impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        match self {
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "Unauthorized").into_response(),
            AppError::BadRequest(message) => (StatusCode::BAD_REQUEST, message).into_response(),
            AppError::Internal(err) => {
                tracing::error!(error = ?err, "Unhandled error");
                (StatusCode::INTERNAL_SERVER_ERROR, "Server error").into_response()
            }
        }
    }
}

impl From<anyhow::Error> for AppError {
    fn from(err: anyhow::Error) -> Self {
        AppError::Internal(err)
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        AppError::Internal(err.into())
    }
}

type AppResult<T> = Result<T, AppError>;

#[derive(Deserialize)]
pub struct GoogleCallbackQuery {
    pub code: String,
    pub state: String,
}

#[derive(sqlx::FromRow)]
struct AdminAuthRow {
    id: Uuid,
    email: String,
    name: String,
    password_hash: String,
}

#[derive(sqlx::FromRow)]
struct UserTokenRow {
    access_token: Option<String>,
    refresh_token: Option<String>,
    token_expires_at: Option<chrono::DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct RotationSyncRow {
    id: Uuid,
    starts_on: NaiveDate,
    ends_on: NaiveDate,
    google_event_id: Option<String>,
    member_id: Option<Uuid>,
    member_name: Option<String>,
    team_name: String,
}

#[derive(sqlx::FromRow)]
struct RotationRangeRow {
    id: Uuid,
    member_id: Option<Uuid>,
    starts_on: NaiveDate,
    ends_on: NaiveDate,
}

pub async fn ensure_admin_user(pool: &PgPool, email: &str, password: &str) -> AppResult<Uuid> {
    let existing = sqlx::query_as::<_, (Uuid,)>("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_optional(pool)
        .await?;

    let user_id = if let Some((id,)) = existing {
        id
    } else {
        let new_id = Uuid::new_v4();
        sqlx::query("INSERT INTO users (id, email, name) VALUES ($1, $2, $3)")
            .bind(new_id)
            .bind(email)
            .bind("Admin")
            .execute(pool)
            .await?;
        new_id
    };

    let existing_auth = sqlx::query_as::<_, (Uuid,)>(
        "SELECT user_id FROM local_auth WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    if existing_auth.is_none() {
        let salt = SaltString::generate(&mut rand::thread_rng());
        let argon2 = argon2::Argon2::default();
        let password_hash = argon2
            .hash_password(password.as_bytes(), &salt)
            .map_err(|err| anyhow!(err))?
            .to_string();

        sqlx::query("INSERT INTO local_auth (user_id, password_hash) VALUES ($1, $2)")
            .bind(user_id)
            .bind(password_hash)
            .execute(pool)
            .await?;
    }

    Ok(user_id)
}

async fn require_user_id(session: &Session) -> AppResult<Uuid> {
    let maybe = session
        .get::<Uuid>("user_id")
        .await
        .map_err(|err| AppError::Internal(err.into()))?;
    maybe.ok_or(AppError::Unauthorized)
}

pub async fn health() -> &'static str {
    "ok"
}

pub async fn me(State(state): State<AppState>, session: Session) -> AppResult<Json<User>> {
    let user_id = require_user_id(&session).await?;
    let user = sqlx::query_as::<_, User>("SELECT id, email, name FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(&state.db)
        .await?;

    Ok(Json(user))
}

pub async fn admin_login(
    State(state): State<AppState>,
    session: Session,
    Json(payload): Json<AdminLoginRequest>,
) -> AppResult<Json<AdminLoginResponse>> {
    let row = sqlx::query_as::<_, AdminAuthRow>(
        "SELECT u.id, u.email, u.name, la.password_hash\n         FROM users u\n         JOIN local_auth la ON la.user_id = u.id\n         WHERE u.email = $1",
    )
    .bind(payload.email.trim())
    .fetch_optional(&state.db)
    .await?;

    let row = row.ok_or(AppError::Unauthorized)?;
    let parsed = argon2::PasswordHash::new(&row.password_hash)
        .map_err(|err| AppError::Internal(anyhow!(err.to_string())))?;
    let argon2 = argon2::Argon2::default();
    if argon2
        .verify_password(payload.password.as_bytes(), &parsed)
        .is_err()
    {
        return Err(AppError::Unauthorized);
    }

    session
        .insert("user_id", row.id)
        .await
        .map_err(|err| AppError::Internal(err.into()))?;

    Ok(Json(AdminLoginResponse {
        id: row.id,
        email: row.email,
        name: row.name,
    }))
}

pub async fn logout(session: Session) -> AppResult<StatusCode> {
    session.clear().await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn google_start(State(state): State<AppState>, session: Session) -> AppResult<Redirect> {
    let client = state
        .google_oauth
        .as_ref()
        .ok_or_else(|| AppError::BadRequest("Google auth not configured".to_string()))?;
    let (auth_url, csrf) = google::auth_url(client);

    session
        .insert("oauth_state", csrf)
        .await
        .map_err(|err| AppError::Internal(err.into()))?;

    Ok(Redirect::to(&auth_url))
}

pub async fn google_callback(
    State(state): State<AppState>,
    session: Session,
    Query(query): Query<GoogleCallbackQuery>,
) -> AppResult<Redirect> {
    let expected_state: Option<String> = session
        .get("oauth_state")
        .await
        .map_err(|err| AppError::Internal(err.into()))?;
    if expected_state.as_deref() != Some(query.state.as_str()) {
        return Err(AppError::BadRequest("Invalid state".to_string()));
    }

    let client = state
        .google_oauth
        .as_ref()
        .ok_or_else(|| AppError::BadRequest("Google auth not configured".to_string()))?;
    let token_info = google::exchange_code(client, query.code).await?;
    let userinfo = google::fetch_userinfo(&state.http, &token_info.access_token).await?;

    let user_id = Uuid::new_v4();
    let token_expires_at = token_info.expires_at;
    let refresh_token = token_info.refresh_token.clone();

    let user = sqlx::query_as::<_, User>(
        "INSERT INTO users (id, email, name, google_id, access_token, refresh_token, token_expires_at)\n         VALUES ($1, $2, $3, $4, $5, $6, $7)\n         ON CONFLICT (google_id) DO UPDATE\n         SET email = EXCLUDED.email,\n             name = EXCLUDED.name,\n             access_token = EXCLUDED.access_token,\n             refresh_token = COALESCE(EXCLUDED.refresh_token, users.refresh_token),\n             token_expires_at = EXCLUDED.token_expires_at,\n             updated_at = now()\n         RETURNING id, email, name",
    )
    .bind(user_id)
    .bind(&userinfo.email)
    .bind(&userinfo.name)
    .bind(&userinfo.id)
    .bind(&token_info.access_token)
    .bind(refresh_token)
    .bind(token_expires_at)
    .fetch_one(&state.db)
    .await?;

    session
        .insert("user_id", user.id)
        .await
        .map_err(|err| AppError::Internal(err.into()))?;

    Ok(Redirect::to("/"))
}

pub async fn list_teams(State(state): State<AppState>, session: Session) -> AppResult<Json<Vec<Team>>> {
    require_user_id(&session).await?;
    let teams = sqlx::query_as::<_, Team>(
        "SELECT id, name, calendar_id, shift_start_time, created_at FROM teams ORDER BY created_at ASC",
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(teams))
}

pub async fn create_team(
    State(state): State<AppState>,
    session: Session,
    Json(payload): Json<CreateTeamRequest>,
) -> AppResult<Json<Team>> {
    require_user_id(&session).await?;
    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::BadRequest("Team name required".to_string()));
    }
    let calendar_id = payload
        .calendar_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string());
    let team = sqlx::query_as::<_, Team>(
        "INSERT INTO teams (id, name, calendar_id)\n         VALUES ($1, $2, $3)\n         RETURNING id, name, calendar_id, shift_start_time, created_at",
    )
    .bind(Uuid::new_v4())
    .bind(name)
    .bind(calendar_id)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(team))
}

pub async fn update_team(
    State(state): State<AppState>,
    session: Session,
    Path(team_id): Path<Uuid>,
    Json(payload): Json<UpdateTeamRequest>,
) -> AppResult<Json<Team>> {
    require_user_id(&session).await?;
    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::BadRequest("Team name required".to_string()));
    }
    let calendar_id = payload
        .calendar_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string());
    let team = sqlx::query_as::<_, Team>(
        "UPDATE teams\n         SET name = $1, calendar_id = $2\n         WHERE id = $3\n         RETURNING id, name, calendar_id, shift_start_time, created_at",
    )
    .bind(name)
    .bind(calendar_id)
    .bind(team_id)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(team))
}

pub async fn delete_team(
    State(state): State<AppState>,
    session: Session,
    Path(team_id): Path<Uuid>,
) -> AppResult<StatusCode> {
    require_user_id(&session).await?;
    sqlx::query("DELETE FROM teams WHERE id = $1")
        .bind(team_id)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_members(
    State(state): State<AppState>,
    session: Session,
    Path(team_id): Path<Uuid>,
) -> AppResult<Json<Vec<Member>>> {
    require_user_id(&session).await?;
    let members = sqlx::query_as::<_, Member>(
        "SELECT id, team_id, full_name, phone, created_at\n         FROM members WHERE team_id = $1\n         ORDER BY created_at ASC",
    )
    .bind(team_id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(members))
}

pub async fn create_member(
    State(state): State<AppState>,
    session: Session,
    Path(team_id): Path<Uuid>,
    Json(payload): Json<CreateMemberRequest>,
) -> AppResult<Json<Member>> {
    require_user_id(&session).await?;
    let full_name = payload.full_name.trim();
    let phone = payload.phone.trim();
    if full_name.is_empty() || phone.is_empty() {
        return Err(AppError::BadRequest("Name and phone required".to_string()));
    }
    let member = sqlx::query_as::<_, Member>(
        "INSERT INTO members (id, team_id, full_name, phone)\n         VALUES ($1, $2, $3, $4)\n         RETURNING id, team_id, full_name, phone, created_at",
    )
    .bind(Uuid::new_v4())
    .bind(team_id)
    .bind(full_name)
    .bind(phone)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(member))
}

pub async fn delete_member(
    State(state): State<AppState>,
    session: Session,
    Path((team_id, member_id)): Path<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    require_user_id(&session).await?;
    let mut tx = state.db.begin().await?;

    sqlx::query(
        "UPDATE rotations\n         SET member_id = NULL, google_event_id = NULL\n         WHERE team_id = $1 AND member_id = $2",
    )
    .bind(team_id)
    .bind(member_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM members WHERE id = $1 AND team_id = $2")
        .bind(member_id)
        .bind(team_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_rotations(
    State(state): State<AppState>,
    session: Session,
    Path(team_id): Path<Uuid>,
) -> AppResult<Json<Vec<RotationView>>> {
    require_user_id(&session).await?;
    let rotations = sqlx::query_as::<_, RotationView>(
        "SELECT r.id, r.team_id, t.name as team_name, r.member_id, m.full_name as member_name,\n                r.starts_on, r.ends_on, r.google_event_id\n         FROM rotations r\n         LEFT JOIN members m ON m.id = r.member_id\n         JOIN teams t ON t.id = r.team_id\n         WHERE r.team_id = $1\n         ORDER BY r.starts_on ASC",
    )
    .bind(team_id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rotations))
}

pub async fn list_all_rotations(
    State(state): State<AppState>,
    session: Session,
) -> AppResult<Json<Vec<RotationView>>> {
    require_user_id(&session).await?;
    let rotations = sqlx::query_as::<_, RotationView>(
        "SELECT r.id, r.team_id, t.name as team_name, r.member_id, m.full_name as member_name,\n                r.starts_on, r.ends_on, r.google_event_id\n         FROM rotations r\n         LEFT JOIN members m ON m.id = r.member_id\n         JOIN teams t ON t.id = r.team_id\n         ORDER BY r.starts_on ASC",
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rotations))
}

pub async fn generate_rotations(
    State(state): State<AppState>,
    session: Session,
    Path(team_id): Path<Uuid>,
    Json(payload): Json<GenerateRotationsRequest>,
) -> AppResult<Json<GenerateRotationsResponse>> {
    require_user_id(&session).await?;
    if let Some(start_time) = payload.start_time.as_deref() {
        let trimmed = start_time.trim();
        if trimmed.is_empty() {
            return Err(AppError::BadRequest("Start time required".to_string()));
        }
        if chrono::NaiveTime::parse_from_str(trimmed, "%H:%M").is_err() {
            return Err(AppError::BadRequest(
                "Start time must be in HH:MM format".to_string(),
            ));
        }
        sqlx::query("UPDATE teams SET shift_start_time = $1 WHERE id = $2")
            .bind(trimmed)
            .bind(team_id)
            .execute(&state.db)
            .await?;
    }

    let members = sqlx::query_as::<_, (Uuid,)>(
        "SELECT id FROM members WHERE team_id = $1 ORDER BY created_at ASC",
    )
    .bind(team_id)
    .fetch_all(&state.db)
    .await?;

    if members.is_empty() {
        return Err(AppError::BadRequest("Add members before generating rotations".to_string()));
    }

    let weeks = payload.weeks.unwrap_or(4).max(1);
    let shift_days = payload.shift_days.unwrap_or(7).max(1);
    let replace = payload.replace.unwrap_or(true);

    let total_days = weeks * 7;
    let total_shifts = (total_days + shift_days - 1) / shift_days;

    let start_date = payload.start_date;
    let end_date = start_date + Duration::days(total_days as i64 - 1);

    let mut tx = state.db.begin().await?;

    if replace {
        sqlx::query(
            "DELETE FROM rotations\n             WHERE team_id = $1\n               AND starts_on <= $2\n               AND ends_on >= $3",
        )
        .bind(team_id)
        .bind(end_date)
        .bind(start_date)
        .execute(&mut *tx)
        .await?;
    }

    let mut created = 0usize;

    for i in 0..total_shifts {
        let member_id = members[i as usize % members.len()].0;
        let shift_start = start_date + Duration::days((i * shift_days) as i64);
        let shift_end = shift_start + Duration::days(shift_days as i64 - 1);

        sqlx::query(
            "INSERT INTO rotations (id, team_id, member_id, starts_on, ends_on)\n             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::new_v4())
        .bind(team_id)
        .bind(member_id)
        .bind(shift_start)
        .bind(shift_end)
        .execute(&mut *tx)
        .await?;
        created += 1;
    }

    tx.commit().await?;

    Ok(Json(GenerateRotationsResponse {
        created,
        start_date,
        end_date,
    }))
}

pub async fn assign_rotation_day(
    State(state): State<AppState>,
    session: Session,
    Path(team_id): Path<Uuid>,
    Json(payload): Json<AssignRotationRequest>,
) -> AppResult<Json<RotationView>> {
    require_user_id(&session).await?;

    let member_exists = sqlx::query_as::<_, (Uuid,)>(
        "SELECT id FROM members WHERE id = $1 AND team_id = $2",
    )
    .bind(payload.member_id)
    .bind(team_id)
    .fetch_optional(&state.db)
    .await?;

    if member_exists.is_none() {
        return Err(AppError::BadRequest(
            "Member does not belong to this team".to_string(),
        ));
    }

    let date = payload.date;
    let mut tx = state.db.begin().await?;

    let existing = sqlx::query_as::<_, RotationRangeRow>(
        "SELECT id, member_id, starts_on, ends_on\n         FROM rotations\n         WHERE team_id = $1 AND starts_on <= $2 AND ends_on >= $2\n         ORDER BY starts_on ASC\n         LIMIT 1",
    )
    .bind(team_id)
    .bind(date)
    .fetch_optional(&mut *tx)
    .await?;

    let assigned_id = if let Some(rotation) = existing {
        if rotation.starts_on == date && rotation.ends_on == date {
            sqlx::query(
                "UPDATE rotations SET member_id = $1, google_event_id = NULL WHERE id = $2",
            )
            .bind(payload.member_id)
            .bind(rotation.id)
            .execute(&mut *tx)
            .await?;
            rotation.id
        } else {
            if date == rotation.starts_on {
                let new_start = date + Duration::days(1);
                sqlx::query(
                    "UPDATE rotations SET starts_on = $1, google_event_id = NULL WHERE id = $2",
                )
                .bind(new_start)
                .bind(rotation.id)
                .execute(&mut *tx)
                .await?;
            } else {
                let new_end = date - Duration::days(1);
                sqlx::query(
                    "UPDATE rotations SET ends_on = $1, google_event_id = NULL WHERE id = $2",
                )
                .bind(new_end)
                .bind(rotation.id)
                .execute(&mut *tx)
                .await?;
            }

            if date > rotation.starts_on && date < rotation.ends_on {
                let after_id = Uuid::new_v4();
                let after_start = date + Duration::days(1);
                sqlx::query(
                    "INSERT INTO rotations (id, team_id, member_id, starts_on, ends_on)\n                     VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(after_id)
                .bind(team_id)
                .bind(rotation.member_id)
                .bind(after_start)
                .bind(rotation.ends_on)
                .execute(&mut *tx)
                .await?;
            }

            let assigned_id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO rotations (id, team_id, member_id, starts_on, ends_on)\n                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(assigned_id)
            .bind(team_id)
            .bind(payload.member_id)
            .bind(date)
            .bind(date)
            .execute(&mut *tx)
            .await?;
            assigned_id
        }
    } else {
        let assigned_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO rotations (id, team_id, member_id, starts_on, ends_on)\n             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(assigned_id)
        .bind(team_id)
        .bind(payload.member_id)
        .bind(date)
        .bind(date)
        .execute(&mut *tx)
        .await?;
        assigned_id
    };

    tx.commit().await?;

    let rotation = sqlx::query_as::<_, RotationView>(
        "SELECT r.id, r.team_id, t.name as team_name, r.member_id, m.full_name as member_name,\n                r.starts_on, r.ends_on, r.google_event_id\n         FROM rotations r\n         LEFT JOIN members m ON m.id = r.member_id\n         JOIN teams t ON t.id = r.team_id\n         WHERE r.id = $1",
    )
    .bind(assigned_id)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(rotation))
}

pub async fn swap_rotation(
    State(state): State<AppState>,
    session: Session,
    Path(rotation_id): Path<Uuid>,
    Json(payload): Json<SwapRotationRequest>,
) -> AppResult<Json<RotationView>> {
    require_user_id(&session).await?;
    let rotation = sqlx::query_as::<_, RotationView>(
        "WITH updated AS (\n            UPDATE rotations\n            SET member_id = $1, google_event_id = NULL\n            WHERE id = $2\n            RETURNING id, team_id, member_id, starts_on, ends_on, google_event_id\n         )\n         SELECT updated.id, updated.team_id, t.name as team_name, updated.member_id,\n                m.full_name as member_name, updated.starts_on, updated.ends_on,\n                updated.google_event_id\n         FROM updated\n         JOIN teams t ON t.id = updated.team_id\n         LEFT JOIN members m ON m.id = updated.member_id",
    )
    .bind(payload.member_id)
    .bind(rotation_id)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(rotation))
}

pub async fn sync_calendar(
    State(state): State<AppState>,
    session: Session,
    Path(team_id): Path<Uuid>,
) -> AppResult<Json<CalendarSyncResponse>> {
    let user_id = require_user_id(&session).await?;

    let client = state
        .google_oauth
        .as_ref()
        .ok_or_else(|| AppError::BadRequest("Google auth not configured".to_string()))?;

    let token_row = sqlx::query_as::<_, UserTokenRow>(
        "SELECT access_token, refresh_token, token_expires_at FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await?;

    let access_token = token_row
        .access_token
        .clone()
        .ok_or_else(|| AppError::BadRequest("Google token missing".to_string()))?;
    let refresh_token = token_row.refresh_token.clone();
    let expires_at = token_row.token_expires_at;

    let refreshed = google::refresh_token_if_needed(
        client,
        access_token.clone(),
        refresh_token.clone(),
        expires_at,
    )
    .await?;

    if refreshed.access_token != access_token
        || refreshed.refresh_token != refresh_token
        || refreshed.expires_at != expires_at
    {
        sqlx::query(
            "UPDATE users SET access_token = $1, refresh_token = $2, token_expires_at = $3, updated_at = now()\n             WHERE id = $4",
        )
        .bind(&refreshed.access_token)
        .bind(&refreshed.refresh_token)
        .bind(&refreshed.expires_at)
        .bind(user_id)
        .execute(&state.db)
        .await?;
    }

    let team_row = sqlx::query_as::<_, (Option<String>, String)>(
        "SELECT calendar_id, shift_start_time FROM teams WHERE id = $1",
    )
    .bind(team_id)
    .fetch_optional(&state.db)
    .await?;

    let (calendar_id_raw, shift_start_time) = team_row
        .ok_or_else(|| AppError::BadRequest("Team not found".to_string()))?;

    let calendar_id = calendar_id_raw
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string())
        .ok_or_else(|| AppError::BadRequest("Team calendar id missing".to_string()))?;

    let shift_time = chrono::NaiveTime::parse_from_str(&shift_start_time, "%H:%M")
        .unwrap_or_else(|_| chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap());
    let shift_time_string = shift_time.format("%H:%M:%S").to_string();

    let rotations = sqlx::query_as::<_, RotationSyncRow>(
        "SELECT r.id, r.starts_on, r.ends_on, r.google_event_id, r.member_id,\n                m.full_name as member_name, t.name as team_name\n         FROM rotations r\n         LEFT JOIN members m ON m.id = r.member_id\n         JOIN teams t ON t.id = r.team_id\n         WHERE r.team_id = $1\n         ORDER BY r.starts_on ASC",
    )
    .bind(team_id)
    .fetch_all(&state.db)
    .await?;

    let mut synced = 0usize;
    let mut group_ids: Vec<Uuid> = Vec::new();
    let mut group_member_id: Option<Uuid> = None;
    let mut group_member_name: Option<String> = None;
    let mut group_team_name: Option<String> = None;
    let mut group_start: Option<NaiveDate> = None;
    let mut group_end: Option<NaiveDate> = None;

    async fn flush_group(
        db: &PgPool,
        http: &Client,
        calendar_id: &str,
        shift_time: &str,
        time_zone: &str,
        access_token: &str,
        group_ids: &mut Vec<Uuid>,
        group_member_name: &mut Option<String>,
        group_team_name: &mut Option<String>,
        group_start: &mut Option<NaiveDate>,
        group_end: &mut Option<NaiveDate>,
        group_member_id: &mut Option<Uuid>,
    ) -> AppResult<usize> {
        if group_ids.is_empty() {
            return Ok(0);
        }

        let member_name = group_member_name.clone().unwrap_or_else(|| "Unknown".to_string());
        let team_name = group_team_name.clone().unwrap_or_else(|| "Team".to_string());
        let start = group_start.unwrap();
        let end = group_end.unwrap();

        let start_dt = format!("{}T{}", start, shift_time);
        let end_dt = format!("{}T{}", end + Duration::days(1), shift_time);

        let event_payload = serde_json::json!({
            "summary": format!("On-call: {}", member_name),
            "description": format!("Team: {}", team_name),
            "start": { "dateTime": start_dt, "timeZone": time_zone },
            "end": { "dateTime": end_dt, "timeZone": time_zone },
        });

        let event_id = google::create_calendar_event(
            http,
            calendar_id,
            access_token,
            event_payload,
        )
        .await?;

        sqlx::query("UPDATE rotations SET google_event_id = $1 WHERE id = ANY($2)")
            .bind(&event_id)
            .bind(&*group_ids)
            .execute(db)
            .await?;

        group_ids.clear();
        *group_member_id = None;
        *group_member_name = None;
        *group_team_name = None;
        *group_start = None;
        *group_end = None;

        Ok(1)
    }

    for rotation in rotations {
        let member_id = rotation.member_id;
        let member_name = rotation.member_name.clone();
        let team_name = rotation.team_name.clone();

        if rotation.google_event_id.is_some() || member_id.is_none() {
            synced += flush_group(
                &state.db,
                &state.http,
                &calendar_id,
                &shift_time_string,
                &state.config.time_zone,
                &refreshed.access_token,
                &mut group_ids,
                &mut group_member_name,
                &mut group_team_name,
                &mut group_start,
                &mut group_end,
                &mut group_member_id,
            )
            .await?;
            continue;
        }

        let member_id = member_id.unwrap();
        let start = rotation.starts_on;
        let end = rotation.ends_on;

        let can_extend = group_member_id == Some(member_id)
            && group_end.is_some()
            && group_end.unwrap() + Duration::days(1) == start;

        if group_ids.is_empty() || can_extend {
            if group_ids.is_empty() {
                group_start = Some(start);
            }
            group_ids.push(rotation.id);
            group_member_id = Some(member_id);
            group_member_name = member_name;
            group_team_name = Some(team_name);
            group_end = Some(end);
        } else {
            synced += flush_group(
                &state.db,
                &state.http,
                &calendar_id,
                &shift_time_string,
                &state.config.time_zone,
                &refreshed.access_token,
                &mut group_ids,
                &mut group_member_name,
                &mut group_team_name,
                &mut group_start,
                &mut group_end,
                &mut group_member_id,
            )
            .await?;
            group_ids.push(rotation.id);
            group_member_id = Some(member_id);
            group_member_name = member_name;
            group_team_name = Some(team_name);
            group_start = Some(start);
            group_end = Some(end);
        }
    }

    synced += flush_group(
        &state.db,
        &state.http,
        &calendar_id,
        &shift_time_string,
        &state.config.time_zone,
        &refreshed.access_token,
        &mut group_ids,
        &mut group_member_name,
        &mut group_team_name,
        &mut group_start,
        &mut group_end,
        &mut group_member_id,
    )
    .await?;

    Ok(Json(CalendarSyncResponse { synced }))
}

pub async fn load_stats(
    State(state): State<AppState>,
    session: Session,
) -> AppResult<Json<HashMap<String, i64>>> {
    require_user_id(&session).await?;
    let mut stats = HashMap::new();

    let team_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM teams")
        .fetch_one(&state.db)
        .await?;
    let member_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM members")
        .fetch_one(&state.db)
        .await?;
    let rotation_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM rotations")
        .fetch_one(&state.db)
        .await?;

    stats.insert("teams".to_string(), team_count.0);
    stats.insert("members".to_string(), member_count.0);
    stats.insert("rotations".to_string(), rotation_count.0);

    Ok(Json(stats))
}
