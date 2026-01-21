use rand::{distributions::Alphanumeric, Rng};
use std::env;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub server_addr: String,
    pub base_url: String,
    pub database_url: String,
    pub time_zone: String,
    pub google_client_id: String,
    pub google_client_secret: String,
    pub google_redirect_url: String,
    pub google_calendar_id: String,
    pub admin_email: String,
    pub admin_password: String,
    pub admin_password_generated: bool,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let server_addr = env::var("SERVER_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".to_string());
        let base_url = env::var("BASE_URL").unwrap_or_else(|_| "http://localhost:3000".to_string());
        let database_url = env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://postgres:postgres@localhost:5432/oncall".to_string());
        let time_zone = env::var("TIME_ZONE").unwrap_or_else(|_| "Europe/Warsaw".to_string());
        let google_client_id = env::var("GOOGLE_CLIENT_ID").unwrap_or_default();
        let google_client_secret = env::var("GOOGLE_CLIENT_SECRET").unwrap_or_default();
        let google_redirect_url = env::var("GOOGLE_REDIRECT_URL")
            .unwrap_or_else(|_| format!("{}/auth/google/callback", base_url));
        let google_calendar_id = env::var("GOOGLE_CALENDAR_ID").unwrap_or_else(|_| "primary".to_string());
        let admin_email = env::var("ADMIN_EMAIL").unwrap_or_else(|_| "admin@oncall.local".to_string());
        let admin_password_env = env::var("ADMIN_PASSWORD").unwrap_or_default();
        let (admin_password, admin_password_generated) = if admin_password_env.is_empty() {
            let generated: String = rand::thread_rng()
                .sample_iter(&Alphanumeric)
                .take(16)
                .map(char::from)
                .collect();
            (generated, true)
        } else {
            (admin_password_env, false)
        };

        Self {
            server_addr,
            base_url,
            database_url,
            time_zone,
            google_client_id,
            google_client_secret,
            google_redirect_url,
            google_calendar_id,
            admin_email,
            admin_password,
            admin_password_generated,
        }
    }

    pub fn google_enabled(&self) -> bool {
        !self.google_client_id.is_empty() && !self.google_client_secret.is_empty()
    }
}
