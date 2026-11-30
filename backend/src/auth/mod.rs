pub mod password;
pub mod tokens;

use async_trait::async_trait;
use axum::{
    extract::FromRequestParts,
    http::{
        header::{AUTHORIZATION, COOKIE, SET_COOKIE},
        request::Parts,
        HeaderMap, HeaderValue,
    },
};
use uuid::Uuid;

use crate::{config::Config, error::AppError, state::AppState};

#[derive(Debug, Clone, Copy)]
pub struct AuthUser(pub Uuid);

#[derive(Debug, Clone, Copy)]
pub struct OptionalUser(pub Option<Uuid>);

#[async_trait]
impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let token = request_token(&parts.headers).ok_or(AppError::Unauthorized)?;
        let user_id = tokens::decode_access(&token, &state.config.jwt_secret)?;
        Ok(Self(user_id))
    }
}

#[async_trait]
impl FromRequestParts<AppState> for OptionalUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let Some(token) = request_token(&parts.headers) else {
            return Ok(Self(None));
        };
        match tokens::decode_access(&token, &state.config.jwt_secret) {
            Ok(user_id) => Ok(Self(Some(user_id))),
            Err(_) => Ok(Self(None)),
        }
    }
}

fn request_token(headers: &HeaderMap) -> Option<String> {
    if let Some(value) = headers.get(AUTHORIZATION) {
        if let Ok(value) = value.to_str() {
            if let Some(token) = value.strip_prefix("Bearer ") {
                return Some(token.trim().to_string());
            }
        }
    }

    cookie_value(headers, "access_token")
}

pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(COOKIE)?.to_str().ok()?;
    raw.split(';').find_map(|part| {
        let (key, value) = part.trim().split_once('=')?;
        if key == name {
            Some(value.to_string())
        } else {
            None
        }
    })
}

pub fn auth_headers(config: &Config, access: &str, refresh: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.append(
        SET_COOKIE,
        cookie(
            "access_token",
            access,
            15 * 60,
            "/",
            config.cookie_secure(),
        ),
    );
    headers.append(
        SET_COOKIE,
        cookie(
            "refresh_token",
            refresh,
            30 * 24 * 60 * 60,
            "/api/v1/auth",
            config.cookie_secure(),
        ),
    );
    headers
}

pub fn cleared_auth_headers(config: &Config) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.append(
        SET_COOKIE,
        cookie("access_token", "", 0, "/", config.cookie_secure()),
    );
    headers.append(
        SET_COOKIE,
        cookie(
            "refresh_token",
            "",
            0,
            "/api/v1/auth",
            config.cookie_secure(),
        ),
    );
    headers
}

fn cookie(name: &str, value: &str, max_age: i64, path: &str, secure: bool) -> HeaderValue {
    let mut cookie = format!(
        "{name}={value}; Path={path}; Max-Age={max_age}; HttpOnly; SameSite=Lax"
    );
    if secure {
        cookie.push_str("; Secure");
    }
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}
