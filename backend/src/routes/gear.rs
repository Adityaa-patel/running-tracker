use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    error::AppError,
    models::Gear,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct CreateGearRequest {
    pub name: String,
    pub brand: Option<String>,
    pub model: Option<String>,
    pub gear_type: String,
    pub max_distance_m: Option<f64>,
    #[serde(default)]
    pub is_default: bool,
}

pub async fn list(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
) -> Result<Json<Vec<Gear>>, AppError> {
    let gear = sqlx::query_as::<_, Gear>(
        r#"
        SELECT id, user_id, name, brand, model, gear_type, max_distance_m,
               total_distance_m, is_default, retired, created_at
        FROM gear
        WHERE user_id = $1
        ORDER BY retired ASC, is_default DESC, created_at ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(gear))
}

pub async fn create(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Json(body): Json<CreateGearRequest>,
) -> Result<Json<Gear>, AppError> {
    if body.name.trim().is_empty() {
        return Err(AppError::bad_request("gear name is required"));
    }
    if !matches!(body.gear_type.as_str(), "shoes" | "bike") {
        return Err(AppError::bad_request("gear_type must be shoes or bike"));
    }
    if let Some(distance) = body.max_distance_m {
        if distance <= 0.0 {
            return Err(AppError::bad_request("max_distance_m must be positive"));
        }
    }

    let mut tx = state.db.begin().await?;

    if body.is_default {
        sqlx::query(
            "UPDATE gear SET is_default = FALSE WHERE user_id = $1 AND gear_type = $2 AND is_default",
        )
        .bind(user_id)
        .bind(&body.gear_type)
        .execute(&mut *tx)
        .await?;
    }

    let gear: Gear = sqlx::query_as(
        r#"
        INSERT INTO gear (user_id, name, brand, model, gear_type, max_distance_m, is_default)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id, user_id, name, brand, model, gear_type, max_distance_m,
                  total_distance_m, is_default, retired, created_at
        "#,
    )
    .bind(user_id)
    .bind(body.name.trim())
    .bind(body.brand)
    .bind(body.model)
    .bind(&body.gear_type)
    .bind(body.max_distance_m)
    .bind(body.is_default)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(gear))
}

pub async fn retire(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(gear_id): Path<Uuid>,
) -> Result<Json<Gear>, AppError> {
    let gear: Option<Gear> = sqlx::query_as(
        r#"
        UPDATE gear
        SET retired = TRUE, is_default = FALSE
        WHERE id = $1 AND user_id = $2
        RETURNING id, user_id, name, brand, model, gear_type, max_distance_m,
                  total_distance_m, is_default, retired, created_at
        "#,
    )
    .bind(gear_id)
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?;

    gear.map(Json).ok_or(AppError::NotFound)
}
