use anyhow::{anyhow, Result};
use chrono::{DateTime, Duration, Utc};
use oauth2::{
    basic::BasicClient, reqwest::async_http_client, AuthorizationCode, AuthUrl, ClientId,
    ClientSecret, CsrfToken, RedirectUrl, RefreshToken, Scope, TokenResponse, TokenUrl,
};
use reqwest::Client;
use serde::Deserialize;

use crate::config::AppConfig;

#[derive(Debug, Deserialize)]
pub struct GoogleUserInfo {
    pub id: String,
    pub email: String,
    pub name: String,
}

#[derive(Debug)]
pub struct GoogleTokenInfo {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
}

pub fn build_oauth_client(config: &AppConfig) -> Result<BasicClient> {
    let auth_url = AuthUrl::new("https://accounts.google.com/o/oauth2/v2/auth".to_string())?;
    let token_url = TokenUrl::new("https://oauth2.googleapis.com/token".to_string())?;

    Ok(BasicClient::new(
        ClientId::new(config.google_client_id.clone()),
        Some(ClientSecret::new(config.google_client_secret.clone())),
        auth_url,
        Some(token_url),
    )
    .set_redirect_uri(RedirectUrl::new(config.google_redirect_url.clone())?))
}

pub fn auth_url(client: &BasicClient) -> (String, String) {
    let (auth_url, csrf_token) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("openid".to_string()))
        .add_scope(Scope::new("email".to_string()))
        .add_scope(Scope::new("profile".to_string()))
        .add_scope(Scope::new(
            "https://www.googleapis.com/auth/calendar".to_string(),
        ))
        .url();

    (auth_url.to_string(), csrf_token.secret().to_string())
}

pub async fn exchange_code(client: &BasicClient, code: String) -> Result<GoogleTokenInfo> {
    let token = client
        .exchange_code(AuthorizationCode::new(code))
        .request_async(async_http_client)
        .await?;

    Ok(GoogleTokenInfo {
        access_token: token.access_token().secret().to_string(),
        refresh_token: token.refresh_token().map(|t| t.secret().to_string()),
        expires_at: token
            .expires_in()
            .map(|d| Utc::now() + Duration::from_std(d).unwrap_or_default()),
    })
}

pub async fn refresh_token_if_needed(
    client: &BasicClient,
    access_token: String,
    refresh_token: Option<String>,
    expires_at: Option<DateTime<Utc>>,
) -> Result<GoogleTokenInfo> {
    let should_refresh = match expires_at {
        Some(expires) => expires <= Utc::now() + Duration::minutes(1),
        None => false,
    };

    if !should_refresh {
        return Ok(GoogleTokenInfo {
            access_token,
            refresh_token,
            expires_at,
        });
    }

    let refresh_token = refresh_token.ok_or_else(|| anyhow!("Missing refresh token"))?;
    let token = client
        .exchange_refresh_token(&RefreshToken::new(refresh_token.clone()))
        .request_async(async_http_client)
        .await?;

    Ok(GoogleTokenInfo {
        access_token: token.access_token().secret().to_string(),
        refresh_token: token
            .refresh_token()
            .map(|t| t.secret().to_string())
            .or(Some(refresh_token)),
        expires_at: token
            .expires_in()
            .map(|d| Utc::now() + Duration::from_std(d).unwrap_or_default()),
    })
}

pub async fn fetch_userinfo(http: &Client, access_token: &str) -> Result<GoogleUserInfo> {
    let response = http
        .get("https://www.googleapis.com/oauth2/v2/userinfo")
        .bearer_auth(access_token)
        .send()
        .await?;

    if !response.status().is_success() {
        return Err(anyhow!("Failed to fetch userinfo"));
    }

    Ok(response.json::<GoogleUserInfo>().await?)
}

pub async fn create_calendar_event(
    http: &Client,
    calendar_id: &str,
    access_token: &str,
    payload: serde_json::Value,
) -> Result<String> {
    let url = format!(
        "https://www.googleapis.com/calendar/v3/calendars/{}/events",
        calendar_id
    );
    let response = http
        .post(url)
        .bearer_auth(access_token)
        .json(&payload)
        .send()
        .await?;

    if !response.status().is_success() {
        return Err(anyhow!("Failed to create calendar event"));
    }

    let body: serde_json::Value = response.json().await?;
    let id = body
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("Missing event id"))?;

    Ok(id.to_string())
}
