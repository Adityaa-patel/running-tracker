use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::{AuthUser, OptionalUser},
    error::AppError,
    models::{LeaderboardEntry, Segment},
    state::AppState,
    telemetry::smoothing,
};

#[derive(Debug, Deserialize)]
pub struct ExploreQuery {
    pub min_lng: f64,
    pub min_lat: f64,
    pub max_lng: f64,
    pub max_lat: f64,
    pub sport_type: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSegmentRequest {
    pub activity_id: Uuid,
    pub name: String,
    pub start_index: i32,
    pub end_index: i32,
}

#[derive(Debug, Deserialize)]
pub struct LeaderboardQuery {
    pub filter: Option<String>,
    pub club_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct SegmentDetail {
    pub segment: Segment,
    pub leaderboard: Vec<LeaderboardEntry>,
    pub effort_count: i64,
}

pub async fn explore(
    State(state): State<AppState>,
    Query(query): Query<ExploreQuery>,
) -> Result<Json<Vec<Segment>>, AppError> {
    if query.min_lng >= query.max_lng || query.min_lat >= query.max_lat {
        return Err(AppError::bad_request("bounding box is inverted"));
    }

    let limit = query.limit.unwrap_or(250).clamp(1, 1000);
    let segments = sqlx::query_as::<_, Segment>(
        r#"
        SELECT
            s.id, s.creator_id, s.name, s.sport_type, s.distance_meters,
            s.elevation_gain_meters, s.avg_grade_percent, s.climb_category,
            s.is_hazardous, ST_AsGeoJSON(s.segment_geom) AS geojson,
            ST_Y(s.start_point::geometry) AS start_lat,
            ST_X(s.start_point::geometry) AS start_lng,
            ST_Y(s.end_point::geometry) AS end_lat,
            ST_X(s.end_point::geometry) AS end_lng,
            s.created_at
        FROM segments s
        WHERE s.segment_geom && ST_MakeEnvelope($1, $2, $3, $4, 4326)
          AND ($5::text IS NULL OR s.sport_type = $5)
        ORDER BY s.created_at DESC
        LIMIT $6
        "#,
    )
    .bind(query.min_lng)
    .bind(query.min_lat)
    .bind(query.max_lng)
    .bind(query.max_lat)
    .bind(query.sport_type)
    .bind(limit)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(segments))
}

pub async fn create(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Json(body): Json<CreateSegmentRequest>,
) -> Result<Json<Segment>, AppError> {
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > 140 {
        return Err(AppError::bad_request("segment name must be 1-140 characters"));
    }
    if body.start_index < 0 || body.end_index <= body.start_index {
        return Err(AppError::bad_request("segment end must come after its start"));
    }

    let activity: Option<(Uuid, String, i64)> = sqlx::query_as(
        r#"
        SELECT a.user_id, a.sport_type,
               (SELECT count(*) FROM activity_streams s WHERE s.activity_id = a.id)
        FROM activities a
        WHERE a.id = $1 AND a.route_geom IS NOT NULL
        "#,
    )
    .bind(body.activity_id)
    .fetch_optional(&state.db)
    .await?;

    let Some((owner_id, sport_type, point_count)) = activity else {
        return Err(AppError::NotFound);
    };
    if owner_id != user_id {
        return Err(AppError::Forbidden);
    }
    if body.end_index as i64 >= point_count {
        return Err(AppError::bad_request("segment range is outside the activity"));
    }

    let last_index = (point_count - 1).max(1) as f64;
    let f_start = body.start_index as f64 / last_index;
    let f_end = body.end_index as f64 / last_index;

    let elevations: Vec<Option<f64>> = sqlx::query_scalar(
        r#"
        SELECT elevation_m
        FROM activity_streams
        WHERE activity_id = $1 AND point_index BETWEEN $2 AND $3
        ORDER BY point_index ASC
        "#,
    )
    .bind(body.activity_id)
    .bind(body.start_index)
    .bind(body.end_index)
    .fetch_all(&state.db)
    .await?;

    let elevation_values: Vec<f64> = elevations
        .into_iter()
        .scan(0.0, |last, value| {
            if let Some(value) = value {
                *last = value;
            }
            Some(*last)
        })
        .collect();
    let (gain, _) = smoothing::elevation_gain_loss(&elevation_values, 1.5);

    let length_m: f64 = sqlx::query_scalar(
        r#"
        SELECT ST_Length(ST_LineSubstring(route_geom, $2, $3)::geography)
        FROM activities
        WHERE id = $1
        "#,
    )
    .bind(body.activity_id)
    .bind(f_start)
    .bind(f_end)
    .fetch_one(&state.db)
    .await?;

    if length_m < 25.0 {
        return Err(AppError::bad_request("segment is too short"));
    }

    let avg_grade = if length_m > 0.0 {
        gain / length_m * 100.0
    } else {
        0.0
    };
    let category = smoothing::climb_category(length_m, avg_grade);

    let segment_id: Uuid = sqlx::query_scalar(
        r#"
        WITH line AS (
            SELECT ST_Force2D(ST_LineSubstring(route_geom, $2, $3)) AS geom
            FROM activities
            WHERE id = $1
        ),
        inserted AS (
            INSERT INTO segments (
                creator_id, name, sport_type, distance_meters, elevation_gain_meters,
                avg_grade_percent, climb_category, segment_geom, start_point, end_point
            )
            SELECT $4, $5, $6, $7, $8, $9, $10, geom,
                   ST_StartPoint(geom)::geography,
                   ST_EndPoint(geom)::geography
            FROM line
            RETURNING id
        )
        SELECT id FROM inserted
        "#,
    )
    .bind(body.activity_id)
    .bind(f_start)
    .bind(f_end)
    .bind(user_id)
    .bind(name)
    .bind(&sport_type)
    .bind(length_m)
    .bind(gain)
    .bind(avg_grade)
    .bind(category)
    .fetch_one(&state.db)
    .await?;

    let backfill: Vec<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM activities WHERE sport_type = $1 AND route_geom IS NOT NULL",
    )
    .bind(&sport_type)
    .fetch_all(&state.db)
    .await?;
    for (activity_id,) in backfill {
        let _ = state.matcher_tx.send(activity_id).await;
    }

    Ok(Json(segment_by_id(&state, segment_id).await?))
}

pub async fn detail(
    State(state): State<AppState>,
    Path(segment_id): Path<Uuid>,
) -> Result<Json<SegmentDetail>, AppError> {
    let segment = segment_by_id(&state, segment_id).await?;
    let leaderboard = top_leaderboard(&state, segment_id, None, "all", None).await?;
    let effort_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM segment_efforts WHERE segment_id = $1")
            .bind(segment_id)
            .fetch_one(&state.db)
            .await?;

    Ok(Json(SegmentDetail {
        segment,
        leaderboard,
        effort_count,
    }))
}

pub async fn leaderboard(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Path(segment_id): Path<Uuid>,
    Query(query): Query<LeaderboardQuery>,
) -> Result<Json<Value>, AppError> {
    let filter = query.filter.as_deref().unwrap_or("all");
    if !matches!(filter, "all" | "following" | "year" | "club") {
        return Err(AppError::bad_request("filter must be all, following, year, or club"));
    }
    if filter == "following" && viewer.is_none() {
        return Err(AppError::Unauthorized);
    }
    if filter == "club" && query.club_id.is_none() {
        return Err(AppError::bad_request("club_id is required for the club filter"));
    }

    let entries = top_leaderboard(&state, segment_id, viewer, filter, query.club_id).await?;
    Ok(Json(json!({ "entries": entries })))
}

async fn segment_by_id(state: &AppState, segment_id: Uuid) -> Result<Segment, AppError> {
    sqlx::query_as::<_, Segment>(
        r#"
        SELECT
            s.id, s.creator_id, s.name, s.sport_type, s.distance_meters,
            s.elevation_gain_meters, s.avg_grade_percent, s.climb_category,
            s.is_hazardous, ST_AsGeoJSON(s.segment_geom) AS geojson,
            ST_Y(s.start_point::geometry) AS start_lat,
            ST_X(s.start_point::geometry) AS start_lng,
            ST_Y(s.end_point::geometry) AS end_lat,
            ST_X(s.end_point::geometry) AS end_lng,
            s.created_at
        FROM segments s
        WHERE s.id = $1
        "#,
    )
    .bind(segment_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)
}

async fn top_leaderboard(
    state: &AppState,
    segment_id: Uuid,
    viewer: Option<Uuid>,
    filter: &str,
    club_id: Option<Uuid>,
) -> Result<Vec<LeaderboardEntry>, AppError> {
    let base = r#"
        WITH best AS (
            SELECT DISTINCT ON (e.user_id)
                e.user_id, e.elapsed_seconds, e.achieved_at, e.is_kom
            FROM segment_efforts e
            WHERE e.segment_id = $1
    "#;

    let filter_clause = match filter {
        "following" => {
            " AND (e.user_id = $2 OR EXISTS (
                    SELECT 1 FROM follows f
                    WHERE f.follower_id = $2 AND f.following_id = e.user_id AND f.status = 'accepted'
                ))"
        }
        "year" => " AND e.achieved_at >= date_trunc('year', now())",
        "club" => {
            " AND EXISTS (
                    SELECT 1 FROM club_members cm
                    WHERE cm.club_id = $2 AND cm.user_id = e.user_id
                )"
        }
        _ => "",
    };

    let sql = format!(
        "{base}
            {filter_clause}
            ORDER BY e.user_id, e.elapsed_seconds ASC
        ),
        ranked AS (
            SELECT *, ROW_NUMBER() OVER (ORDER BY elapsed_seconds ASC) AS rank
            FROM best
        )
        SELECT
            r.rank, r.user_id, u.username, u.display_name, u.avatar_url,
            r.elapsed_seconds, r.achieved_at, r.is_kom
        FROM ranked r
        JOIN users u ON u.id = r.user_id
        ORDER BY r.rank ASC
        LIMIT 100"
    );

    let mut query = sqlx::query_as::<_, LeaderboardEntry>(&sql).bind(segment_id);
    if filter == "following" {
        query = query.bind(viewer);
    }
    if filter == "club" {
        query = query.bind(club_id);
    }

    Ok(query.fetch_all(&state.db).await?)
}
