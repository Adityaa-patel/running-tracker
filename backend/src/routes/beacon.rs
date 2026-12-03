use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::json;
use uuid::Uuid;

use crate::{error::AppError, state::AppState};

pub async fn view(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    let row: Option<(Uuid, String, String, String, chrono::DateTime<chrono::Utc>, String, String, Option<String>)> =
        sqlx::query_as(
            r#"
            SELECT
                ls.activity_id, ls.status, a.title, a.sport_type, a.start_time,
                u.username, u.display_name, u.avatar_url
            FROM live_sessions ls
            JOIN activities a ON a.id = ls.activity_id
            JOIN users u ON u.id = ls.user_id
            WHERE ls.beacon_token = $1
            "#,
        )
        .bind(&token)
        .fetch_optional(&state.db)
        .await?;

    let Some((
        activity_id,
        status,
        title,
        sport_type,
        start_time,
        username,
        display_name,
        avatar_url,
    )) = row
    else {
        return Err(AppError::NotFound);
    };

    let last_point: Option<(f64, f64, chrono::DateTime<chrono::Utc>, f64, Option<f64>)> =
        sqlx::query_as(
            r#"
            SELECT
                ST_Y(location::geometry), ST_X(location::geometry),
                recorded_at, elapsed_sec, speed_mps
            FROM activity_streams
            WHERE activity_id = $1
            ORDER BY point_index DESC
            LIMIT 1
            "#,
        )
        .bind(activity_id)
        .fetch_optional(&state.db)
        .await?;

    Ok(Json(json!({
        "activity_id": activity_id,
        "status": status,
        "title": title,
        "sport_type": sport_type,
        "start_time": start_time,
        "athlete": {
            "username": username,
            "display_name": display_name,
            "avatar_url": avatar_url
        },
        "last_point": last_point.map(|(lat, lng, recorded_at, elapsed, speed)| json!({
            "lat": lat,
            "lng": lng,
            "recorded_at": recorded_at,
            "elapsed_sec": elapsed,
            "speed_mps": speed
        }))
    })))
}
