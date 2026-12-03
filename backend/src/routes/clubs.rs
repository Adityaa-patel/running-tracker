use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, OptionalUser},
    error::AppError,
    models::{Club, ClubLeaderboardEntry},
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct CreateClubRequest {
    pub name: String,
    pub description: Option<String>,
    pub sport_type: Option<String>,
    pub city: Option<String>,
    pub cover_url: Option<String>,
    #[serde(default)]
    pub is_private: bool,
}

pub async fn list(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
) -> Result<Json<Vec<Club>>, AppError> {
    let clubs = sqlx::query_as::<_, Club>(
        r#"
        SELECT
            c.id, c.owner_id, c.name, c.description, c.sport_type, c.city,
            c.cover_url, c.is_private,
            (SELECT count(*) FROM club_members cm WHERE cm.club_id = c.id) AS member_count,
            EXISTS (
                SELECT 1 FROM club_members cm
                WHERE cm.club_id = c.id AND cm.user_id = $1
            ) AS is_member,
            c.created_at
        FROM clubs c
        WHERE NOT c.is_private
           OR EXISTS (
                SELECT 1 FROM club_members cm
                WHERE cm.club_id = c.id AND cm.user_id = $1
           )
        ORDER BY c.created_at DESC
        "#,
    )
    .bind(viewer)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(clubs))
}

pub async fn create(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Json(body): Json<CreateClubRequest>,
) -> Result<Json<Club>, AppError> {
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(AppError::bad_request("club name must be 1-100 characters"));
    }

    let mut tx = state.db.begin().await?;
    let club_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO clubs (owner_id, name, description, sport_type, city, cover_url, is_private)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(name)
    .bind(body.description)
    .bind(body.sport_type)
    .bind(body.city)
    .bind(body.cover_url)
    .bind(body.is_private)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("INSERT INTO club_members (club_id, user_id, role) VALUES ($1, $2, 'admin')")
        .bind(club_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    let club = sqlx::query_as::<_, Club>(
        r#"
        SELECT
            c.id, c.owner_id, c.name, c.description, c.sport_type, c.city,
            c.cover_url, c.is_private, 1::bigint AS member_count,
            TRUE AS is_member, c.created_at
        FROM clubs c WHERE c.id = $1
        "#,
    )
    .bind(club_id)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(club))
}

pub async fn join(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(club_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM clubs WHERE id = $1)")
        .bind(club_id)
        .fetch_one(&state.db)
        .await?;
    if !exists {
        return Err(AppError::NotFound);
    }

    sqlx::query(
        "INSERT INTO club_members (club_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(club_id)
    .bind(user_id)
    .execute(&state.db)
    .await?;

    Ok(Json(json!({ "ok": true })))
}

pub async fn leaderboard(
    State(state): State<AppState>,
    Path(club_id): Path<Uuid>,
) -> Result<Json<Vec<ClubLeaderboardEntry>>, AppError> {
    let entries = sqlx::query_as::<_, ClubLeaderboardEntry>(
        r#"
        WITH members AS (
            SELECT user_id FROM club_members WHERE club_id = $1
        ),
        measured AS (
            SELECT
                a.user_id,
                coalesce(sum(a.distance_meters), 0)::float8 AS distance_meters,
                coalesce(sum(a.elevation_gain_meters), 0)::float8 AS elevation_gain_meters,
                coalesce(sum(a.moving_seconds), 0)::bigint AS moving_seconds
            FROM activities a
            JOIN members m ON m.user_id = a.user_id
            WHERE a.start_time >= date_trunc('week', now())
              AND a.visibility <> 'private'
            GROUP BY a.user_id
        )
        SELECT
            ROW_NUMBER() OVER (ORDER BY measured.distance_meters DESC) AS rank,
            measured.user_id,
            u.username,
            u.display_name,
            measured.distance_meters,
            measured.elevation_gain_meters,
            measured.moving_seconds
        FROM measured
        JOIN users u ON u.id = measured.user_id
        ORDER BY rank ASC
        LIMIT 100
        "#,
    )
    .bind(club_id)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(entries))
}
