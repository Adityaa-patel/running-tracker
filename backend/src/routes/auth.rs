use axum::{
    extract::State,
    http::{header::USER_AGENT, HeaderMap},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    auth::{self, password, tokens, AuthUser},
    error::AppError,
    models::User,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub email: String,
    pub password: String,
    pub display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub identifier: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub user: User,
    pub access_token: String,
    pub expires_in: i64,
}

pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<RegisterRequest>,
) -> Result<Response, AppError> {
    let username = body.username.trim().to_ascii_lowercase();
    if !(3..=32).contains(&username.len())
        || !username.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(AppError::bad_request(
            "username must be 3-32 lowercase letters, numbers, or underscores",
        ));
    }

    let email = body.email.trim().to_ascii_lowercase();
    if !email.contains('@') || email.len() > 255 {
        return Err(AppError::bad_request("enter a valid email address"));
    }

    let display_name = body
        .display_name
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| username.clone());

    let hash = password::hash_password(&body.password)?;

    let user_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO users (username, email, password_hash, display_name)
        VALUES ($1, $2, $3, $4)
        RETURNING id
        "#,
    )
    .bind(&username)
    .bind(&email)
    .bind(&hash)
    .bind(display_name.trim())
    .fetch_one(&state.db)
    .await?;

    let user = common_user(&state, user_id).await?;
    finish_login(&state, &headers, user).await
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<LoginRequest>,
) -> Result<Response, AppError> {
    let identifier = body.identifier.trim().to_ascii_lowercase();
    let row: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, password_hash FROM users WHERE lower(email) = $1 OR username = $1",
    )
    .bind(&identifier)
    .fetch_optional(&state.db)
    .await?;

    let Some((user_id, hash)) = row else {
        return Err(AppError::Unauthorized);
    };

    if !password::verify_password(&body.password, &hash)? {
        return Err(AppError::Unauthorized);
    }

    let user = common_user(&state, user_id).await?;
    finish_login(&state, &headers, user).await
}

pub async fn refresh(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let raw = auth::cookie_value(&headers, "refresh_token").ok_or(AppError::Unauthorized)?;
    let hash = tokens::hash_refresh_token(&raw);

    let row: Option<(Uuid, Uuid)> = sqlx::query_as(
        r#"
        UPDATE refresh_tokens
        SET revoked_at = now()
        WHERE token_hash = $1
          AND revoked_at IS NULL
          AND expires_at > now()
        RETURNING id, user_id
        "#,
    )
    .bind(&hash)
    .fetch_optional(&state.db)
    .await?;

    let Some((_, user_id)) = row else {
        return Err(AppError::Unauthorized);
    };

    let user = common_user(&state, user_id).await?;
    finish_login(&state, &headers, user).await
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    if let Some(raw) = auth::cookie_value(&headers, "refresh_token") {
        let hash = tokens::hash_refresh_token(&raw);
        sqlx::query("UPDATE refresh_tokens SET revoked_at = now() WHERE token_hash = $1")
            .bind(hash)
            .execute(&state.db)
            .await?;
    }

    let mut response_headers = auth::cleared_auth_headers(&state.config);
    response_headers.insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    Ok((response_headers, Json(serde_json::json!({ "ok": true }))).into_response())
}

pub async fn me(State(state): State<AppState>, user: AuthUser) -> Result<Json<User>, AppError> {
    Ok(Json(common_user(&state, user.0).await?))
}

async fn finish_login(
    state: &AppState,
    request_headers: &HeaderMap,
    user: User,
) -> Result<Response, AppError> {
    let (access, expires_in) = tokens::issue_access(user.id, &state.config.jwt_secret)?;
    let (refresh_hash, refresh_raw) = tokens::new_refresh_token();
    let user_agent = request_headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("unknown")
        .to_string();

    sqlx::query(
        r#"
        INSERT INTO refresh_tokens (user_id, token_hash, user_agent, expires_at)
        VALUES ($1, $2, $3, $4)
        "#,
    )
    .bind(user.id)
    .bind(&refresh_hash)
    .bind(user_agent)
    .bind(Utc::now() + Duration::days(30))
    .execute(&state.db)
    .await?;

    let response_headers = auth::auth_headers(&state.config, &access, &refresh_raw);
    Ok((
        response_headers,
        Json(AuthResponse {
            user,
            access_token: access,
            expires_in,
        }),
    )
        .into_response())
}

async fn common_user(state: &AppState, user_id: Uuid) -> Result<User, AppError> {
    let query = format!("{} WHERE u.id = $1", User::SELECT);
    sqlx::query_as::<_, User>(&query)
        .bind(user_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound)
}
