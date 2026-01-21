use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Team {
    pub id: Uuid,
    pub name: String,
    pub calendar_id: Option<String>,
    pub shift_start_time: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Member {
    pub id: Uuid,
    pub team_id: Uuid,
    pub full_name: String,
    pub phone: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct RotationView {
    pub id: Uuid,
    pub team_id: Uuid,
    pub team_name: String,
    pub member_id: Option<Uuid>,
    pub member_name: Option<String>,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub google_event_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AdminLoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AdminLoginResponse {
    pub id: Uuid,
    pub email: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateTeamRequest {
    pub name: String,
    pub calendar_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTeamRequest {
    pub name: String,
    pub calendar_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateMemberRequest {
    pub full_name: String,
    pub phone: String,
}

#[derive(Debug, Deserialize)]
pub struct GenerateRotationsRequest {
    pub start_date: NaiveDate,
    pub start_time: Option<String>,
    pub weeks: Option<u32>,
    pub shift_days: Option<u32>,
    pub replace: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct AssignRotationRequest {
    pub date: NaiveDate,
    pub member_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct SwapRotationRequest {
    pub member_id: Uuid,
}

#[derive(Debug, Serialize)]
pub struct GenerateRotationsResponse {
    pub created: usize,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
}

#[derive(Debug, Serialize)]
pub struct CalendarSyncResponse {
    pub synced: usize,
}
