mod config;
mod google;
mod handlers;
mod models;

use anyhow::Result;
use axum::{
    routing::{delete, get, post, put},
    Router,
};
use config::AppConfig;
use handlers::{
    admin_login, assign_rotation_day, create_member, create_team, delete_member, delete_team,
    generate_rotations, google_callback, google_start, health, list_all_rotations, list_members,
    list_rotations, list_teams, load_stats, logout, me, swap_rotation, sync_calendar, update_team,
    AppState,
};
use sqlx::postgres::PgPoolOptions;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;
use tower_sessions::{Expiry, MemoryStore, SessionManagerLayer};

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let config = AppConfig::from_env();

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    let admin_id = handlers::ensure_admin_user(&pool, &config.admin_email, &config.admin_password)
        .await?;

    tracing::info!(
        admin_email = %config.admin_email,
        admin_password = %config.admin_password,
        admin_user_id = %admin_id,
        "Admin credentials"
    );

    if !config.google_enabled() {
        tracing::warn!("Google OAuth not configured; Google login will be disabled");
    }

    let google_oauth = if config.google_enabled() {
        Some(google::build_oauth_client(&config)?)
    } else {
        None
    };

    let http = reqwest::Client::builder()
        .user_agent("oncall-app/0.1")
        .build()?;

    let state = AppState {
        db: pool,
        config: config.clone(),
        google_oauth,
        http,
    };

    let store = MemoryStore::default();
    let session_layer = SessionManagerLayer::new(store)
        .with_expiry(Expiry::OnInactivity(time::Duration::hours(12)))
        .with_secure(false);

    let api = Router::new()
        .route("/health", get(health))
        .route("/me", get(me))
        .route("/stats", get(load_stats))
        .route("/teams", get(list_teams).post(create_team))
        .route("/teams/:team_id", put(update_team).delete(delete_team))
        .route("/teams/:team_id/members", get(list_members).post(create_member))
        .route("/teams/:team_id/members/:member_id", delete(delete_member))
        .route("/teams/:team_id/rotations", get(list_rotations))
        .route("/teams/:team_id/rotations/assign", post(assign_rotation_day))
        .route(
            "/teams/:team_id/rotations/generate",
            post(generate_rotations),
        )
        .route("/teams/:team_id/calendar/sync", post(sync_calendar))
        .route("/rotations", get(list_all_rotations))
        .route("/rotations/:rotation_id/swap", post(swap_rotation));

    let auth = Router::new()
        .route("/admin/login", post(admin_login))
        .route("/logout", post(logout))
        .route("/google/start", get(google_start))
        .route("/google/callback", get(google_callback));

    let static_service = ServeDir::new("frontend")
        .not_found_service(ServeFile::new("frontend/index.html"));

    let app = Router::new()
        .nest("/api", api)
        .nest("/auth", auth)
        .fallback_service(static_service)
        .layer(TraceLayer::new_for_http())
        .layer(session_layer)
        .with_state(state);

    tracing::info!(addr = %config.server_addr, "Server listening");

    let listener = tokio::net::TcpListener::bind(&config.server_addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
