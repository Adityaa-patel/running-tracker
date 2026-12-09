use axum::{
    extract::{Query, State},
    Json,
};
use chrono::{Datelike, Utc};
use serde::Deserialize;

use crate::{auth::AuthUser, error::AppError, models::CalendarActivity, state::AppState};

#[derive(Debug, Deserialize)]
pub struct CalendarQuery {
    pub year: Option<i32>,
    pub month: Option<i32>,
}

pub async fn month(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Query(query): Query<CalendarQuery>,
) -> Result<Json<Vec<CalendarActivity>>, AppError> {
    let now = Utc::now();
    let year = query.year.unwrap_or_else(|| now.year());
    let month = query.month.unwrap_or_else(|| now.month() as i32);

    if !(1970..=2200).contains(&year) {
        return Err(AppError::bad_request("year is outside the supported range"));
    }
    if !(1..=12).contains(&month) {
        return Err(AppError::bad_request("month must be between 1 and 12"));
    }

    let activities = sqlx::query_as::<_, CalendarActivity>(
        r#"
        SELECT
            id, title, sport_type, visibility, start_time, distance_meters,
            moving_seconds, elevation_gain_meters
        FROM activities
        WHERE user_id = $1
          AND start_time >= make_date($2, $3, 1)
          AND start_time < make_date($2, $3, 1) + interval '1 month'
        ORDER BY start_time ASC
        "#,
    )
    .bind(user_id)
    .bind(year)
    .bind(month)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(activities))
}
