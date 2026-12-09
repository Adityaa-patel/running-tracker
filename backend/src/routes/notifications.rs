use axum::{
    extract::State,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    error::AppError,
    models::Notification,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct NotificationQuery {
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct NotificationResponse {
    pub items: Vec<Notification>,
    pub unread: i64,
}

#[derive(Debug, Deserialize)]
pub struct MarkReadRequest {
    pub ids: Option<Vec<Uuid>>,
}

pub async fn list(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    axum::extract::Query(query): axum::extract::Query<NotificationQuery>,
) -> Result<Json<NotificationResponse>, AppError> {
    let limit = query.limit.unwrap_or(30).clamp(1, 100);
    let items = sqlx::query_as::<_, Notification>(
        r#"
        SELECT id, user_id, kind, payload, read_at, created_at
        FROM notifications
        WHERE user_id = $1
        ORDER BY created_at DESC
        LIMIT $2
        "#,
    )
    .bind(user_id)
    .bind(limit)
    .fetch_all(&state.db)
    .await?;

    let unread: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM notifications WHERE user_id = $1 AND read_at IS NULL",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(NotificationResponse { items, unread }))
}

pub async fn mark_read(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Json(body): Json<MarkReadRequest>,
) -> Result<Json<Value>, AppError> {
    if let Some(ids) = body.ids {
        sqlx::query(
            "UPDATE notifications SET read_at = now() WHERE user_id = $1 AND id = ANY($2) AND read_at IS NULL",
        )
        .bind(user_id)
        .bind(ids)
        .execute(&state.db)
        .await?;
    } else {
        sqlx::query(
            "UPDATE notifications SET read_at = now() WHERE user_id = $1 AND read_at IS NULL",
        )
        .bind(user_id)
        .execute(&state.db)
        .await?;
    }

    Ok(Json(json!({ "ok": true })))
}

pub async fn create(
    state: &AppState,
    user_id: Uuid,
    kind: &str,
    payload: Value,
) -> Result<(), AppError> {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO notifications (user_id, kind, payload) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(user_id)
    .bind(kind)
    .bind(&payload)
    .fetch_one(&state.db)
    .await?;

    let mut redis = state.redis.clone();
    let envelope = json!({
        "id": id,
        "kind": kind,
        "payload": payload,
    });
    let _: Result<i64, _> = redis::cmd("PUBLISH")
        .arg(format!("notifications:{user_id}"))
        .arg(envelope.to_string())
        .query_async(&mut redis)
        .await;

    Ok(())
}
