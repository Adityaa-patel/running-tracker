use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{Datelike, Duration, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::{auth::AuthUser, error::AppError, models::Goal, state::AppState};

const METRICS: &[&str] = &[
    "distance_meters",
    "elevation_gain_meters",
    "moving_seconds",
    "activity_count",
];

const SPORTS: &[&str] = &[
    "run", "trail_run", "ride", "gravel_ride", "mtb", "hike", "walk", "swim",
];

#[derive(Debug, Deserialize)]
pub struct CreateGoalRequest {
    pub title: String,
    pub metric: String,
    pub period: String,
    pub sport_type: Option<String>,
    pub target_value: f64,
}

#[derive(Debug, Deserialize)]
pub struct ToggleGoalRequest {
    pub active: bool,
}

const GOAL_SELECT: &str = r#"
    SELECT
        g.id, g.user_id, g.title, g.metric, g.period, g.sport_type,
        g.target_value, g.starts_on, g.ends_on, g.active, g.created_at,
        coalesce((
            SELECT CASE g.metric
                WHEN 'distance_meters' THEN sum(a.distance_meters)::float8
                WHEN 'elevation_gain_meters' THEN sum(a.elevation_gain_meters)::float8
                WHEN 'moving_seconds' THEN sum(a.moving_seconds)::float8
                WHEN 'activity_count' THEN count(a.id)::float8
                ELSE 0
            END
            FROM activities a
            WHERE a.user_id = g.user_id
              AND a.start_time::date BETWEEN g.starts_on AND g.ends_on
              AND (g.sport_type IS NULL OR g.sport_type = a.sport_type)
        ), 0)::float8 AS current_value
    FROM goals g
"#;

pub async fn list(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
) -> Result<Json<Vec<Goal>>, AppError> {
    let sql = format!(
        "{GOAL_SELECT} WHERE g.user_id = $1 AND g.active AND g.ends_on >= current_date ORDER BY g.created_at DESC"
    );
    let goals = sqlx::query_as::<_, Goal>(&sql)
        .bind(user_id)
        .fetch_all(&state.db)
        .await?;
    Ok(Json(goals))
}

pub async fn create(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Json(body): Json<CreateGoalRequest>,
) -> Result<Json<Goal>, AppError> {
    let title = body.title.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return Err(AppError::bad_request("goal title must be 1-120 characters"));
    }
    if !METRICS.contains(&body.metric.as_str()) {
        return Err(AppError::bad_request("unknown goal metric"));
    }
    if !matches!(body.period.as_str(), "week" | "month" | "year") {
        return Err(AppError::bad_request("period must be week, month, or year"));
    }
    if let Some(sport) = body.sport_type.as_deref() {
        if !SPORTS.contains(&sport) {
            return Err(AppError::bad_request("unknown sport_type"));
        }
    }
    if !body.target_value.is_finite() || body.target_value <= 0.0 {
        return Err(AppError::bad_request("target_value must be positive"));
    }

    let (starts_on, ends_on) = period_bounds(&body.period);

    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO goals (
            user_id, title, metric, period, sport_type, target_value,
            starts_on, ends_on
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(title)
    .bind(&body.metric)
    .bind(&body.period)
    .bind(body.sport_type)
    .bind(body.target_value)
    .bind(starts_on)
    .bind(ends_on)
    .fetch_one(&state.db)
    .await?;

    let sql = format!("{GOAL_SELECT} WHERE g.id = $1");
    let goal = sqlx::query_as::<_, Goal>(&sql)
        .bind(id)
        .fetch_one(&state.db)
        .await?;
    Ok(Json(goal))
}

pub async fn toggle(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(goal_id): Path<Uuid>,
    Json(body): Json<ToggleGoalRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let changed: Option<(Uuid,)> = sqlx::query_as(
        "UPDATE goals SET active = $1 WHERE id = $2 AND user_id = $3 RETURNING id",
    )
    .bind(body.active)
    .bind(goal_id)
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?;

    if changed.is_none() {
        return Err(AppError::NotFound);
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn delete(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(goal_id): Path<Uuid>,
) -> Result<axum::http::StatusCode, AppError> {
    let deleted: Option<(Uuid,)> =
        sqlx::query_as("DELETE FROM goals WHERE id = $1 AND user_id = $2 RETURNING id")
            .bind(goal_id)
            .bind(user_id)
            .fetch_optional(&state.db)
            .await?;

    if deleted.is_none() {
        return Err(AppError::NotFound);
    }
    Ok(axum::http::StatusCode::NO_CONTENT)
}

fn period_bounds(period: &str) -> (NaiveDate, NaiveDate) {
    let today = Utc::now().date_naive();
    match period {
        "week" => {
            let start = today - Duration::days(today.weekday().num_days_from_monday() as i64);
            (start, start + Duration::days(6))
        }
        "month" => {
            let start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1)
                .unwrap_or(today);
            let (next_year, next_month) = if today.month() == 12 {
                (today.year() + 1, 1)
            } else {
                (today.year(), today.month() + 1)
            };
            let next = NaiveDate::from_ymd_opt(next_year, next_month, 1).unwrap_or(start);
            (start, next - Duration::days(1))
        }
        _ => {
            let start = NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap_or(today);
            let end = NaiveDate::from_ymd_opt(today.year(), 12, 31).unwrap_or(today);
            (start, end)
        }
    }
}
