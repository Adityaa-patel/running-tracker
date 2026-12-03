use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, OptionalUser},
    error::AppError,
    models::Challenge,
    state::AppState,
};

pub async fn list(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
) -> Result<Json<Vec<Challenge>>, AppError> {
    let challenges = sqlx::query_as::<_, Challenge>(
        r#"
        SELECT
            c.id, c.title, c.description, c.sport_type, c.metric, c.target_value,
            c.starts_at, c.ends_at, c.badge_url,
            (SELECT count(*) FROM challenge_participants cp WHERE cp.challenge_id = c.id)
                AS participant_count,
            (cp.user_id IS NOT NULL) AS joined,
            cp.current_value,
            cp.completed_at
        FROM challenges c
        LEFT JOIN challenge_participants cp
            ON cp.challenge_id = c.id AND cp.user_id = $1
        ORDER BY c.ends_at ASC, c.starts_at ASC
        "#,
    )
    .bind(viewer)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(challenges))
}

pub async fn join(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(challenge_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM challenges WHERE id = $1)")
            .bind(challenge_id)
            .fetch_one(&state.db)
            .await?;
    if !exists {
        return Err(AppError::NotFound);
    }

    sqlx::query(
        r#"
        INSERT INTO challenge_participants (challenge_id, user_id)
        VALUES ($1, $2)
        ON CONFLICT DO NOTHING
        "#,
    )
    .bind(challenge_id)
    .bind(user_id)
    .execute(&state.db)
    .await?;

    Ok(Json(json!({ "ok": true })))
}
