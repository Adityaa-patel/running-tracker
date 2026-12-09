use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, OptionalUser},
    error::AppError,
    models::{
        AthleteStats, AthleteSummary, BestEffortRecord, FeedItem, FollowCounts, Gear,
        ProfileResponse, TrainingWeek, User,
    },
    routes::common,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProfileRequest {
    pub display_name: Option<String>,
    pub bio: Option<String>,
    pub city: Option<String>,
    pub country: Option<String>,
    pub weight_kg: Option<f64>,
    pub ftp_watts: Option<i32>,
    pub max_hr: Option<i32>,
    pub resting_hr: Option<i32>,
    pub avatar_url: Option<String>,
    pub privacy_default: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PrivacyRequest {
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub radius_m: Option<i32>,
    #[serde(default)]
    pub clear: bool,
}

pub async fn profile(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Path(username): Path<String>,
) -> Result<Json<ProfileResponse>, AppError> {    let mut user = common::user_by_username(&state, &username).await?;
    let is_owner = viewer == Some(user.id);

    if !is_owner {
        user.email.clear();
        user.privacy_zone_lat = None;
        user.privacy_zone_lng = None;
    }

    let follows = match viewer {
        Some(viewer_id) if viewer_id != user.id => {
            common::is_following(&state, viewer_id, user.id).await?
        }
        _ => false,
    };

    let stats = sqlx::query_as::<_, AthleteStats>(
        r#"
        SELECT
            count(*) AS activity_count,
            coalesce(sum(distance_meters), 0)::float8 AS distance_meters,
            coalesce(sum(elevation_gain_meters), 0)::float8 AS elevation_gain_meters,
            coalesce(sum(moving_seconds), 0)::bigint AS moving_seconds
        FROM activities
        WHERE user_id = $1
          AND ($2 OR visibility = 'public' OR (visibility = 'followers' AND $3))
        "#,
    )
    .bind(user.id)
    .bind(is_owner)
    .bind(follows)
    .fetch_one(&state.db)
    .await?;

    let follow = sqlx::query_as::<_, FollowCounts>(
        r#"
        SELECT
            (SELECT count(*) FROM follows WHERE following_id = $1 AND status = 'accepted') AS followers,
            (SELECT count(*) FROM follows WHERE follower_id = $1 AND status = 'accepted') AS following,
            EXISTS (
                SELECT 1 FROM follows
                WHERE follower_id = $2 AND following_id = $1 AND status = 'accepted'
            ) AS is_following,
            EXISTS (
                SELECT 1 FROM follows
                WHERE follower_id = $1 AND following_id = $2 AND status = 'accepted'
            ) AS follows_you
        "#,
    )
    .bind(user.id)
    .bind(viewer)
    .fetch_one(&state.db)
    .await?;

    let gear = if is_owner {
        sqlx::query_as::<_, Gear>(
            r#"
            SELECT id, user_id, name, brand, model, gear_type,
                   max_distance_m, total_distance_m, is_default, retired, created_at
            FROM gear
            WHERE user_id = $1
            ORDER BY retired ASC, is_default DESC, created_at ASC
            "#,
        )
        .bind(user.id)
        .fetch_all(&state.db)
        .await?
    } else {
        Vec::new()
    };

    let training_log = sqlx::query_as::<_, TrainingWeek>(
        r#"
        WITH weeks AS (
            SELECT generate_series(
                date_trunc('week', now()) - interval '51 weeks',
                date_trunc('week', now()),
                interval '1 week'
            )::date AS week_start
        ),
        filtered AS (
            SELECT *
            FROM activities
            WHERE user_id = $1
              AND ($2 OR visibility = 'public' OR (visibility = 'followers' AND $3))
        ),
        weekly AS (
            SELECT
                date_trunc('week', start_time)::date AS week_start,
                count(DISTINCT date_trunc('day', start_time)) AS active_days,
                sum(distance_meters)::float8 AS distance_meters,
                sum(elevation_gain_meters)::float8 AS elevation_gain_meters,
                sum(moving_seconds)::bigint AS moving_seconds
            FROM filtered
            GROUP BY 1
        ),
        by_sport AS (
            SELECT
                grouped.week_start,
                jsonb_object_agg(grouped.sport_type, grouped.distance) AS sports
            FROM (
                SELECT
                    sport_type,
                    date_trunc('week', start_time)::date AS week_start,
                    sum(distance_meters)::float8 AS distance
                FROM filtered
                GROUP BY sport_type, date_trunc('week', start_time)
            ) grouped
            GROUP BY grouped.week_start
        )
        SELECT
            w.week_start,
            coalesce(weekly.distance_meters, 0)::float8,
            coalesce(weekly.elevation_gain_meters, 0)::float8,
            coalesce(weekly.moving_seconds, 0)::bigint,
            coalesce(weekly.active_days, 0)::bigint,
            coalesce(by_sport.sports, '{}'::jsonb)
        FROM weeks w
        LEFT JOIN weekly ON weekly.week_start = w.week_start
        LEFT JOIN by_sport ON by_sport.week_start = w.week_start
        ORDER BY w.week_start ASC
        "#,
    )
    .bind(user.id)
    .bind(is_owner)
    .bind(follows)
    .fetch_all(&state.db)
    .await?;

    let recent = sqlx::query_as::<_, FeedItem>(
        r#"
        SELECT
            a.id, a.user_id, a.title, a.description, a.sport_type, a.visibility,
            a.start_time, a.elapsed_seconds, a.moving_seconds, a.distance_meters,
            a.elevation_gain_meters, a.avg_speed_mps, a.relative_effort,
            a.encoded_polyline,
            (SELECT count(*) FROM kudos k WHERE k.activity_id = a.id) AS kudos_count,
            (SELECT count(*) FROM comments c WHERE c.activity_id = a.id) AS comment_count,
            CASE WHEN $4::uuid IS NULL THEN FALSE ELSE EXISTS (
                SELECT 1 FROM kudos k WHERE k.activity_id = a.id AND k.user_id = $4
            ) END AS has_kudos,
            u.username AS athlete_username,
            u.display_name AS athlete_display_name,
            u.avatar_url AS athlete_avatar_url
        FROM activities a
        JOIN users u ON u.id = a.user_id
        WHERE a.user_id = $1
          AND ($2 OR a.visibility = 'public' OR (a.visibility = 'followers' AND $3))
        ORDER BY a.start_time DESC, a.id DESC
        LIMIT 6
        "#,
    )
    .bind(user.id)
    .bind(is_owner)
    .bind(follows)
    .bind(viewer)
    .fetch_all(&state.db)
    .await?;

    let records = sqlx::query_as::<_, BestEffortRecord>(
        r#"
        WITH best AS (
            SELECT DISTINCT ON (e.distance_meters)
                e.distance_meters,
                e.elapsed_seconds,
                e.achieved_at,
                e.activity_id,
                a.title
            FROM activity_best_efforts e
            JOIN activities a ON a.id = e.activity_id
            WHERE e.user_id = $1
              AND ($2 OR a.visibility = 'public' OR (a.visibility = 'followers' AND $3))
            ORDER BY e.distance_meters ASC, e.elapsed_seconds ASC
        )
        SELECT distance_meters, elapsed_seconds, achieved_at, activity_id, title
        FROM best
        ORDER BY distance_meters ASC
        "#,
    )
    .bind(user.id)
    .bind(is_owner)
    .bind(follows)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(ProfileResponse {
        user,
        stats,
        follow,
        gear,
        training_log,
        records,
        recent,
    }))
}

pub async fn update_me(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Json(body): Json<UpdateProfileRequest>,
) -> Result<Json<User>, AppError> {
    validate_optional(body.weight_kg, 20.0, 400.0, "weight_kg")?;
    validate_optional_i32(body.ftp_watts, 0, 2500, "ftp_watts")?;
    validate_optional_i32(body.max_hr, 60, 260, "max_hr")?;
    validate_optional_i32(body.resting_hr, 25, 140, "resting_hr")?;
    if let Some(ref privacy) = body.privacy_default {
        if !matches!(privacy.as_str(), "public" | "followers" | "private") {
            return Err(AppError::bad_request(
                "privacy_default must be public, followers, or private",
            ));
        }
    }

    sqlx::query(
        r#"
        UPDATE users SET
            display_name = coalesce($1, display_name),
            bio = CASE WHEN $2::text IS NULL THEN bio WHEN $2 = '' THEN NULL ELSE $2 END,
            city = CASE WHEN $3::text IS NULL THEN city WHEN $3 = '' THEN NULL ELSE $3 END,
            country = CASE WHEN $4::text IS NULL THEN country WHEN $4 = '' THEN NULL ELSE $4 END,
            weight_kg = coalesce($5, weight_kg),
            ftp_watts = coalesce($6, ftp_watts),
            max_hr = coalesce($7, max_hr),
            resting_hr = coalesce($8, resting_hr),
            avatar_url = CASE WHEN $9::text IS NULL THEN avatar_url WHEN $9 = '' THEN NULL ELSE $9 END,
            privacy_default = coalesce($10, privacy_default)
        WHERE id = $11
        "#,
    )
    .bind(body.display_name.filter(|value| !value.trim().is_empty()))
    .bind(body.bio)
    .bind(body.city)
    .bind(body.country)
    .bind(body.weight_kg)
    .bind(body.ftp_watts)
    .bind(body.max_hr)
    .bind(body.resting_hr)
    .bind(body.avatar_url)
    .bind(body.privacy_default)
    .bind(user_id)
    .execute(&state.db)
    .await?;

    Ok(Json(common::user_by_id(&state, user_id).await?))
}

pub async fn update_privacy(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Json(body): Json<PrivacyRequest>,
) -> Result<Json<User>, AppError> {
    if !body.clear && body.lat.is_some() != body.lng.is_some() {
        return Err(AppError::bad_request(
            "privacy zone needs both lat and lng, or neither",
        ));
    }

    if let (Some(lat), Some(lng)) = (body.lat, body.lng) {
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lng) {
            return Err(AppError::bad_request("privacy zone coordinates are out of range"));
        }
    }

    if let Some(radius) = body.radius_m {
        if !(100..=1000).contains(&radius) {
            return Err(AppError::bad_request(
                "privacy zone radius must be between 100 and 1000 metres",
            ));
        }
    }

    let has_center = body.lat.is_some() && body.lng.is_some() && !body.clear;

    sqlx::query(
        r#"
        UPDATE users SET
            privacy_zone_center = CASE
                WHEN $1 THEN NULL
                WHEN $2 THEN ST_SetSRID(ST_MakePoint($4, $3), 4326)::geography
                ELSE privacy_zone_center
            END,
            privacy_zone_radius_m = coalesce($5, privacy_zone_radius_m)
        WHERE id = $6
        "#,
    )
    .bind(body.clear)
    .bind(has_center)
    .bind(body.lat)
    .bind(body.lng)
    .bind(body.radius_m)
    .bind(user_id)
    .execute(&state.db)
    .await?;

    Ok(Json(common::user_by_id(&state, user_id).await?))
}

pub async fn search(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Vec<AthleteSummary>>, AppError> {
    let term = query.q.unwrap_or_default().trim().to_string();
    if term.len() < 2 {
        return Ok(Json(Vec::new()));
    }
    let limit = query.limit.unwrap_or(20).clamp(1, 50);
    let pattern = format!("%{term}%");

    let athletes = sqlx::query_as::<_, AthleteSummary>(
        r#"
        SELECT id, username, display_name, avatar_url, city, country
        FROM users
        WHERE username ILIKE $1 OR display_name ILIKE $1
        ORDER BY username ASC
        LIMIT $2
        "#,
    )
    .bind(pattern)
    .bind(limit)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(athletes))
}

pub async fn followers(
    State(state): State<AppState>,
    Path(username): Path<String>,
) -> Result<Json<Vec<AthleteSummary>>, AppError> {
    let user = common::user_by_username(&state, &username).await?;
    let rows = sqlx::query_as::<_, AthleteSummary>(
        r#"
        SELECT u.id, u.username, u.display_name, u.avatar_url, u.city, u.country
        FROM follows f
        JOIN users u ON u.id = f.follower_id
        WHERE f.following_id = $1 AND f.status = 'accepted'
        ORDER BY f.created_at DESC
        LIMIT 500
        "#,
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

pub async fn following(
    State(state): State<AppState>,
    Path(username): Path<String>,
) -> Result<Json<Vec<AthleteSummary>>, AppError> {
    let user = common::user_by_username(&state, &username).await?;
    let rows = sqlx::query_as::<_, AthleteSummary>(
        r#"
        SELECT u.id, u.username, u.display_name, u.avatar_url, u.city, u.country
        FROM follows f
        JOIN users u ON u.id = f.following_id
        WHERE f.follower_id = $1 AND f.status = 'accepted'
        ORDER BY f.created_at DESC
        LIMIT 500
        "#,
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

pub async fn follow(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(target_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    if user_id == target_id {
        return Err(AppError::bad_request("you cannot follow yourself"));
    }

    let target: Option<(String,)> =
        sqlx::query_as("SELECT privacy_default FROM users WHERE id = $1")
            .bind(target_id)
            .fetch_optional(&state.db)
            .await?;

    let Some((privacy,)) = target else {
        return Err(AppError::NotFound);
    };

    let status = if privacy == "private" {
        "pending"
    } else {
        "accepted"
    };

    let existing: Option<(String,)> = sqlx::query_as(
        "SELECT status FROM follows WHERE follower_id = $1 AND following_id = $2",
    )
    .bind(user_id)
    .bind(target_id)
    .fetch_optional(&state.db)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO follows (follower_id, following_id, status)
        VALUES ($1, $2, $3)
        ON CONFLICT (follower_id, following_id)
        DO UPDATE SET status = EXCLUDED.status
        "#,
    )
    .bind(user_id)
    .bind(target_id)
    .bind(status)
    .execute(&state.db)
    .await?;

    if existing.is_none() {
        if let Ok(actor) = common::user_by_id(&state, user_id).await {
            let kind = if status == "pending" {
                "follow_request"
            } else {
                "new_follower"
            };
            let _ = crate::routes::notifications::create(
                &state,
                target_id,
                kind,
                json!({
                    "user_id": user_id,
                    "username": actor.username,
                    "display_name": actor.display_name
                }),
            )
            .await;
        }
    }

    Ok(Json(json!({ "status": status })))
}

pub async fn unfollow(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(target_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    sqlx::query("DELETE FROM follows WHERE follower_id = $1 AND following_id = $2")
        .bind(user_id)
        .bind(target_id)
        .execute(&state.db)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn accept_follow_request(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(follower_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let updated: Option<(Uuid,)> = sqlx::query_as(
        r#"
        UPDATE follows SET status = 'accepted'
        WHERE follower_id = $1 AND following_id = $2 AND status = 'pending'
        RETURNING follower_id
        "#,
    )
    .bind(follower_id)
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?;

    if updated.is_none() {
        return Err(AppError::NotFound);
    }

    sqlx::query(
        r#"
        UPDATE notifications SET read_at = now()
        WHERE user_id = $2
          AND kind = 'follow_request'
          AND read_at IS NULL
          AND payload->>'user_id' = $1::text
        "#,
    )
    .bind(follower_id)
    .bind(user_id)
    .execute(&state.db)
    .await?;

    Ok(Json(json!({ "status": "accepted" })))
}

pub async fn decline_follow_request(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(follower_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let deleted: Option<(Uuid,)> = sqlx::query_as(
        r#"
        DELETE FROM follows
        WHERE follower_id = $1 AND following_id = $2 AND status = 'pending'
        RETURNING follower_id
        "#,
    )
    .bind(follower_id)
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?;

    if deleted.is_none() {
        return Err(AppError::NotFound);
    }

    sqlx::query(
        r#"
        UPDATE notifications SET read_at = now()
        WHERE user_id = $2
          AND kind = 'follow_request'
          AND read_at IS NULL
          AND payload->>'user_id' = $1::text
        "#,
    )
    .bind(follower_id)
    .bind(user_id)
    .execute(&state.db)
    .await?;

    Ok(Json(json!({ "status": "declined" })))
}

fn validate_optional(
    value: Option<f64>,
    minimum: f64,
    maximum: f64,
    field: &str,
) -> Result<(), AppError> {
    if let Some(value) = value {
        if !(minimum..=maximum).contains(&value) {
            return Err(AppError::bad_request(format!(
                "{field} must be between {minimum} and {maximum}"
            )));
        }
    }
    Ok(())
}

fn validate_optional_i32(
    value: Option<i32>,
    minimum: i32,
    maximum: i32,
    field: &str,
) -> Result<(), AppError> {
    if let Some(value) = value {
        if !(minimum..=maximum).contains(&value) {
            return Err(AppError::bad_request(format!(
                "{field} must be between {minimum} and {maximum}"
            )));
        }
    }
    Ok(())
}
