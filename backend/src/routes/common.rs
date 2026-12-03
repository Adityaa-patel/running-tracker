use uuid::Uuid;

use crate::{
    error::AppError,
    models::{ActivitySummary, StreamPoint, User},
    state::AppState,
    telemetry::{privacy::haversine_m, PrivacyZone},
};

pub async fn user_by_id(state: &AppState, user_id: Uuid) -> Result<User, AppError> {
    let query = format!("{} WHERE u.id = $1", User::SELECT);
    sqlx::query_as::<_, User>(&query)
        .bind(user_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound)
}

pub async fn user_by_username(state: &AppState, username: &str) -> Result<User, AppError> {
    let query = format!("{} WHERE u.username = lower($1)", User::SELECT);
    sqlx::query_as::<_, User>(&query)
        .bind(username)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound)
}

pub fn privacy_zone(user: &User) -> Option<PrivacyZone> {
    match (user.privacy_zone_lat, user.privacy_zone_lng) {
        (Some(lat), Some(lng)) => Some(PrivacyZone {
            lat,
            lng,
            radius_m: user.privacy_zone_radius_m as f64,
        }),
        _ => None,
    }
}

pub async fn is_following(
    state: &AppState,
    follower_id: Uuid,
    following_id: Uuid,
) -> Result<bool, AppError> {
    let following: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM follows
            WHERE follower_id = $1 AND following_id = $2 AND status = 'accepted'
        )
        "#,
    )
    .bind(follower_id)
    .bind(following_id)
    .fetch_one(&state.db)
    .await?;
    Ok(following)
}

pub async fn can_view(
    state: &AppState,
    viewer: Option<Uuid>,
    owner_id: Uuid,
    visibility: &str,
) -> Result<bool, AppError> {
    if viewer == Some(owner_id) {
        return Ok(true);
    }

    match visibility {
        "public" => Ok(true),
        "followers" => match viewer {
            Some(viewer_id) => is_following(state, viewer_id, owner_id).await,
            None => Ok(false),
        },
        _ => Ok(false),
    }
}

pub async fn activity_summary(
    state: &AppState,
    activity_id: Uuid,
) -> Result<ActivitySummary, AppError> {
    sqlx::query_as::<_, ActivitySummary>(
        r#"
        SELECT
            a.id, a.user_id, a.gear_id, a.title, a.description, a.sport_type,
            a.visibility, a.start_time, a.timezone, a.elapsed_seconds,
            a.moving_seconds, a.distance_meters, a.elevation_gain_meters,
            a.elevation_loss_meters, a.avg_speed_mps, a.max_speed_mps,
            a.avg_hr, a.max_hr, a.avg_cadence, a.avg_watts, a.normalized_power,
            a.calories, a.relative_effort, a.encoded_polyline, a.splits_json,
            a.created_at,
            u.username AS athlete_username,
            u.display_name AS athlete_display_name,
            u.avatar_url AS athlete_avatar_url
        FROM activities a
        JOIN users u ON u.id = a.user_id
        WHERE a.id = $1
        "#,
    )
    .bind(activity_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)
}

pub async fn streams(state: &AppState, activity_id: Uuid) -> Result<Vec<StreamPoint>, AppError> {
    let rows = sqlx::query_as::<_, StreamPoint>(
        r#"
        SELECT
            point_index,
            recorded_at,
            elapsed_sec,
            ST_Y(location::geometry) AS lat,
            ST_X(location::geometry) AS lng,
            elevation_m,
            speed_mps,
            grade_percent,
            heart_rate,
            cadence,
            watts,
            temperature_c
        FROM activity_streams
        WHERE activity_id = $1
        ORDER BY point_index ASC
        "#,
    )
    .bind(activity_id)
    .fetch_all(&state.db)
    .await?;
    Ok(rows)
}

/// Streams contain the same sensitive coordinates as the route. For viewers other
/// than the owner the first and last samples inside the privacy circle are
/// removed before serialization, matching what the heatmap sees.
pub fn clip_streams(points: &[StreamPoint], zone: Option<&PrivacyZone>) -> Vec<StreamPoint> {
    let Some(zone) = zone else {
        return points.to_vec();
    };
    if points.is_empty() {
        return Vec::new();
    }

    let inside = |point: &StreamPoint| {
        haversine_m(point.lat, point.lng, zone.lat, zone.lng) <= zone.radius_m
    };

    let mut start = 0;
    while start < points.len() && inside(&points[start]) {
        start += 1;
    }

    let mut end = points.len() as isize - 1;
    while end >= 0 && inside(&points[end as usize]) {
        end -= 1;
    }

    if start >= points.len() || end < 0 || start as isize > end {
        return Vec::new();
    }

    points[start..=end as usize].to_vec()
}

pub async fn activity_counts(
    state: &AppState,
    activity_id: Uuid,
    viewer: Option<Uuid>,
) -> Result<(i64, i64, bool), AppError> {
    let kudos: i64 =
        sqlx::query_scalar("SELECT count(*) FROM kudos WHERE activity_id = $1")
            .bind(activity_id)
            .fetch_one(&state.db)
            .await?;
    let comments: i64 =
        sqlx::query_scalar("SELECT count(*) FROM comments WHERE activity_id = $1")
            .bind(activity_id)
            .fetch_one(&state.db)
            .await?;
    let has_kudos = match viewer {
        Some(viewer_id) => sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM kudos WHERE activity_id = $1 AND user_id = $2)",
        )
        .bind(activity_id)
        .bind(viewer_id)
        .fetch_one(&state.db)
        .await?,
        None => false,
    };
    Ok((kudos, comments, has_kudos))
}
