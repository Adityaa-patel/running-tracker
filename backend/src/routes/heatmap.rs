use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderValue, Response},
    response::Response as AxumResponse,
};
use serde::Deserialize;

use crate::{
    auth::tokens,
    error::AppError,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct TileQuery {
    pub token: Option<String>,
    pub sport_type: Option<String>,
}

pub async fn tile(
    State(state): State<AppState>,
    Path((z, x, y)): Path<(i32, i32, i32)>,
    Query(query): Query<TileQuery>,
) -> Result<AxumResponse, AppError> {
    if !(0..=22).contains(&z) {
        return Err(AppError::bad_request("zoom must be between 0 and 22"));
    }
    let tile_size = 1i64 << z;
    if x < 0 || y < 0 || (x as i64) >= tile_size || (y as i64) >= tile_size {
        return Err(AppError::bad_request("tile coordinates are outside the zoom level"));
    }

    let token = query.token.ok_or(AppError::Unauthorized)?;
    let user_id = tokens::decode_access(&token, &state.config.jwt_secret)?;

    let sport = query.sport_type.filter(|value| !value.is_empty());
    let tile: Vec<u8> = sqlx::query_scalar(
        "SELECT get_personal_heatmap_tiles($1, $2, $3, $4, $5)",
    )
    .bind(z)
    .bind(x)
    .bind(y)
    .bind(user_id)
    .bind(sport)
    .fetch_one(&state.db)
    .await?;

    let mut response = Response::builder()
        .status(axum::http::StatusCode::OK)
        .body(Body::from(tile))
        .map_err(|_| AppError::Internal("could not build tile response".into()))?;

    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/x-protobuf"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=60"),
    );
    Ok(response)
}
