use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, OptionalUser},
    error::AppError,
    models::FeedItem,
    routes::common,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct FeedQuery {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct FeedResponse {
    pub items: Vec<FeedItem>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CommentRequest {
    pub body: String,
    pub parent_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct CommentView {
    pub id: Uuid,
    pub activity_id: Uuid,
    pub user_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub body: String,
    pub created_at: DateTime<Utc>,
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
}

pub async fn list(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Query(query): Query<FeedQuery>,
) -> Result<Json<FeedResponse>, AppError> {
    let limit = query.limit.unwrap_or(20).clamp(1, 50);
    let cursor = query
        .cursor
        .as_deref()
        .map(parse_cursor)
        .transpose()?;

    let items = if let Some(viewer_id) = viewer {
        let query = match cursor {
            Some((time, id)) => {
                sqlx::query_as::<_, FeedItem>(FEED_VIEWER)
                    .bind(viewer_id)
                    .bind(time)
                    .bind(id)
                    .bind(limit + 1)
                    .fetch_all(&state.db)
                    .await?
            }
            None => {
                sqlx::query_as::<_, FeedItem>(FEED_VIEWER_NO_CURSOR)
                    .bind(viewer_id)
                    .bind(limit + 1)
                    .fetch_all(&state.db)
                    .await?
            }
        };
        query
    } else {
        match cursor {
            Some((time, id)) => {
                sqlx::query_as::<_, FeedItem>(FEED_ANON)
                    .bind(time)
                    .bind(id)
                    .bind(limit + 1)
                    .fetch_all(&state.db)
                    .await?
            }
            None => {
                sqlx::query_as::<_, FeedItem>(FEED_ANON_NO_CURSOR)
                    .bind(limit + 1)
                    .fetch_all(&state.db)
                    .await?
            }
        }
    };

    let mut items = items;
    let has_more = items.len() as i64 > limit;
    if has_more {
        items.truncate(limit as usize);
    }
    let next_cursor = if has_more {
        items.last().map(|item| format!("{}|{}", item.start_time.to_rfc3339(), item.id))
    } else {
        None
    };

    Ok(Json(FeedResponse { items, next_cursor }))
}

pub async fn add_kudos(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(activity_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    ensure_visible(&state, Some(user_id), activity_id).await?;

    let activity: Option<(Uuid, String)> =
        sqlx::query_as("SELECT user_id, title FROM activities WHERE id = $1")
            .bind(activity_id)
            .fetch_optional(&state.db)
            .await?;

    let inserted: Option<(Uuid,)> = sqlx::query_as(
        "INSERT INTO kudos (activity_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING RETURNING activity_id",
    )
    .bind(activity_id)
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?;

    if inserted.is_some() {
        if let Some((owner_id, title)) = activity {
            if owner_id != user_id {
                if let Ok(actor) = common::user_by_id(&state, user_id).await {
                    let _ = crate::routes::notifications::create(
                        &state,
                        owner_id,
                        "kudos",
                        json!({
                            "activity_id": activity_id,
                            "title": title,
                            "from": actor.username,
                            "display_name": actor.display_name
                        }),
                    )
                    .await;
                }
            }
        }
    }

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM kudos WHERE activity_id = $1")
        .bind(activity_id)
        .fetch_one(&state.db)
        .await?;

    Ok(Json(json!({ "kudos_count": count, "has_kudos": true })))
}

pub async fn remove_kudos(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(activity_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    sqlx::query("DELETE FROM kudos WHERE activity_id = $1 AND user_id = $2")
        .bind(activity_id)
        .bind(user_id)
        .execute(&state.db)
        .await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM kudos WHERE activity_id = $1")
        .bind(activity_id)
        .fetch_one(&state.db)
        .await?;

    Ok(Json(json!({ "kudos_count": count, "has_kudos": false })))
}

pub async fn comments(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Path(activity_id): Path<Uuid>,
) -> Result<Json<Vec<CommentView>>, AppError> {
    ensure_visible(&state, viewer, activity_id).await?;

    let comments = sqlx::query_as::<_, CommentView>(
        r#"
        SELECT
            c.id, c.activity_id, c.user_id, c.parent_id, c.body, c.created_at,
            u.username, u.display_name, u.avatar_url
        FROM comments c
        JOIN users u ON u.id = c.user_id
        WHERE c.activity_id = $1
        ORDER BY c.created_at ASC
        "#,
    )
    .bind(activity_id)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(comments))
}

pub async fn add_comment(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(activity_id): Path<Uuid>,
    Json(body): Json<CommentRequest>,
) -> Result<Json<CommentView>, AppError> {
    ensure_visible(&state, Some(user_id), activity_id).await?;

    let text = body.body.trim();
    if text.is_empty() {
        return Err(AppError::bad_request("comment cannot be empty"));
    }
    if text.chars().count() > 2000 {
        return Err(AppError::bad_request("comment is too long"));
    }

    if let Some(parent_id) = body.parent_id {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM comments WHERE id = $1 AND activity_id = $2)",
        )
        .bind(parent_id)
        .bind(activity_id)
        .fetch_one(&state.db)
        .await?;
        if !exists {
            return Err(AppError::bad_request("parent comment does not belong to this activity"));
        }
    }

    let comment = sqlx::query_as::<_, CommentView>(
        r#"
        WITH inserted AS (
            INSERT INTO comments (activity_id, user_id, parent_id, body)
            VALUES ($1, $2, $3, $4)
            RETURNING id, activity_id, user_id, parent_id, body, created_at
        )
        SELECT
            i.id, i.activity_id, i.user_id, i.parent_id, i.body, i.created_at,
            u.username, u.display_name, u.avatar_url
        FROM inserted i
        JOIN users u ON u.id = i.user_id
        "#,
    )
    .bind(activity_id)
    .bind(user_id)
    .bind(body.parent_id)
    .bind(text)
    .fetch_one(&state.db)
    .await?;

    let activity: Option<(Uuid, String)> =
        sqlx::query_as("SELECT user_id, title FROM activities WHERE id = $1")
            .bind(activity_id)
            .fetch_optional(&state.db)
            .await?;

    if let Some((owner_id, title)) = activity {
        if owner_id != user_id {
            let excerpt: String = text.chars().take(80).collect();
            let _ = crate::routes::notifications::create(
                &state,
                owner_id,
                "comment",
                json!({
                    "activity_id": activity_id,
                    "title": title,
                    "comment_id": comment.id,
                    "excerpt": excerpt,
                    "from": comment.username,
                    "display_name": comment.display_name
                }),
            )
            .await;
        }
    }

    Ok(Json(comment))
}

async fn ensure_visible(
    state: &AppState,
    viewer: Option<Uuid>,
    activity_id: Uuid,
) -> Result<(), AppError> {
    let row: Option<(Uuid, String)> =
        sqlx::query_as("SELECT user_id, visibility FROM activities WHERE id = $1")
            .bind(activity_id)
            .fetch_optional(&state.db)
            .await?;
    let Some((owner, visibility)) = row else {
        return Err(AppError::NotFound);
    };
    if common::can_view(state, viewer, owner, &visibility).await? {
        Ok(())
    } else {
        Err(AppError::NotFound)
    }
}

fn parse_cursor(cursor: &str) -> Result<(DateTime<Utc>, Uuid), AppError> {
    let (time, id) = cursor
        .split_once('|')
        .ok_or_else(|| AppError::bad_request("invalid feed cursor"))?;
    let time = DateTime::parse_from_rfc3339(time)
        .map_err(|_| AppError::bad_request("invalid feed cursor timestamp"))?
        .with_timezone(&Utc);
    let id = Uuid::parse_str(id).map_err(|_| AppError::bad_request("invalid feed cursor id"))?;
    Ok((time, id))
}

const FEED_VIEWER: &str = r#"
    SELECT
        a.id, a.user_id, a.title, a.description, a.sport_type, a.visibility,
        a.start_time, a.elapsed_seconds, a.moving_seconds, a.distance_meters,
        a.elevation_gain_meters, a.avg_speed_mps, a.relative_effort,
        a.encoded_polyline,
        (SELECT count(*) FROM kudos k WHERE k.activity_id = a.id) AS kudos_count,
        (SELECT count(*) FROM comments c WHERE c.activity_id = a.id) AS comment_count,
        EXISTS (SELECT 1 FROM kudos k WHERE k.activity_id = a.id AND k.user_id = $1) AS has_kudos,
        u.username AS athlete_username,
        u.display_name AS athlete_display_name,
        u.avatar_url AS athlete_avatar_url
    FROM activities a
    JOIN users u ON u.id = a.user_id
    WHERE (
        a.user_id = $1
        OR EXISTS (
            SELECT 1 FROM follows f
            WHERE f.follower_id = $1 AND f.following_id = a.user_id AND f.status = 'accepted'
        )
        OR EXISTS (
            SELECT 1 FROM club_members mine
            JOIN club_members theirs ON theirs.club_id = mine.club_id
            WHERE mine.user_id = $1 AND theirs.user_id = a.user_id
        )
    )
    AND (
        a.visibility = 'public'
        OR a.user_id = $1
        OR (
            a.visibility = 'followers'
            AND EXISTS (
                SELECT 1 FROM follows f
                WHERE f.follower_id = $1 AND f.following_id = a.user_id AND f.status = 'accepted'
            )
        )
    )
    AND (a.start_time, a.id) < ($2, $3)
    ORDER BY a.start_time DESC, a.id DESC
    LIMIT $4
"#;

const FEED_VIEWER_NO_CURSOR: &str = r#"
    SELECT
        a.id, a.user_id, a.title, a.description, a.sport_type, a.visibility,
        a.start_time, a.elapsed_seconds, a.moving_seconds, a.distance_meters,
        a.elevation_gain_meters, a.avg_speed_mps, a.relative_effort,
        a.encoded_polyline,
        (SELECT count(*) FROM kudos k WHERE k.activity_id = a.id) AS kudos_count,
        (SELECT count(*) FROM comments c WHERE c.activity_id = a.id) AS comment_count,
        EXISTS (SELECT 1 FROM kudos k WHERE k.activity_id = a.id AND k.user_id = $1) AS has_kudos,
        u.username AS athlete_username,
        u.display_name AS athlete_display_name,
        u.avatar_url AS athlete_avatar_url
    FROM activities a
    JOIN users u ON u.id = a.user_id
    WHERE (
        a.user_id = $1
        OR EXISTS (
            SELECT 1 FROM follows f
            WHERE f.follower_id = $1 AND f.following_id = a.user_id AND f.status = 'accepted'
        )
        OR EXISTS (
            SELECT 1 FROM club_members mine
            JOIN club_members theirs ON theirs.club_id = mine.club_id
            WHERE mine.user_id = $1 AND theirs.user_id = a.user_id
        )
    )
    AND (
        a.visibility = 'public'
        OR a.user_id = $1
        OR (
            a.visibility = 'followers'
            AND EXISTS (
                SELECT 1 FROM follows f
                WHERE f.follower_id = $1 AND f.following_id = a.user_id AND f.status = 'accepted'
            )
        )
    )
    ORDER BY a.start_time DESC, a.id DESC
    LIMIT $2
"#;

const FEED_ANON: &str = r#"
    SELECT
        a.id, a.user_id, a.title, a.description, a.sport_type, a.visibility,
        a.start_time, a.elapsed_seconds, a.moving_seconds, a.distance_meters,
        a.elevation_gain_meters, a.avg_speed_mps, a.relative_effort,
        a.encoded_polyline,
        (SELECT count(*) FROM kudos k WHERE k.activity_id = a.id) AS kudos_count,
        (SELECT count(*) FROM comments c WHERE c.activity_id = a.id) AS comment_count,
        FALSE AS has_kudos,
        u.username AS athlete_username,
        u.display_name AS athlete_display_name,
        u.avatar_url AS athlete_avatar_url
    FROM activities a
    JOIN users u ON u.id = a.user_id
    WHERE a.visibility = 'public'
      AND (a.start_time, a.id) < ($1, $2)
    ORDER BY a.start_time DESC, a.id DESC
    LIMIT $3
"#;

const FEED_ANON_NO_CURSOR: &str = r#"
    SELECT
        a.id, a.user_id, a.title, a.description, a.sport_type, a.visibility,
        a.start_time, a.elapsed_seconds, a.moving_seconds, a.distance_meters,
        a.elevation_gain_meters, a.avg_speed_mps, a.relative_effort,
        a.encoded_polyline,
        (SELECT count(*) FROM kudos k WHERE k.activity_id = a.id) AS kudos_count,
        (SELECT count(*) FROM comments c WHERE c.activity_id = a.id) AS comment_count,
        FALSE AS has_kudos,
        u.username AS athlete_username,
        u.display_name AS athlete_display_name,
        u.avatar_url AS athlete_avatar_url
    FROM activities a
    JOIN users u ON u.id = a.user_id
    WHERE a.visibility = 'public'
    ORDER BY a.start_time DESC, a.id DESC
    LIMIT $1
"#;
