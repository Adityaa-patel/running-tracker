use chrono::{DateTime, Utc};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::ActivitySummary,
    routes::common,
    state::AppState,
    telemetry::pipeline::PipelineOutput,
};

#[allow(clippy::too_many_arguments)]
pub(crate) async fn insert_processed_activity(
    state: &AppState,
    user_id: Uuid,
    activity_id: Uuid,
    gear_id: Option<Uuid>,
    title: &str,
    description: Option<&str>,
    sport_type: &str,
    visibility: &str,
    timezone: &str,
    processed: &PipelineOutput,
    raw_key: Option<&str>,
) -> Result<ActivitySummary, AppError> {
    let splits = serde_json::to_value(&processed.splits)
        .map_err(|_| AppError::Internal("could not serialize splits".into()))?;

    let mut tx = state.db.begin().await?;

    sqlx::query(
        r#"
        INSERT INTO activities (
            id, user_id, gear_id, title, description, sport_type, visibility,
            start_time, timezone, elapsed_seconds, moving_seconds, distance_meters,
            elevation_gain_meters, elevation_loss_meters, avg_speed_mps, max_speed_mps,
            avg_hr, max_hr, avg_cadence, avg_watts, normalized_power, calories,
            relative_effort, route_geom, public_route_geom, encoded_polyline,
            splits_json, raw_file_key
        ) VALUES (
            $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,
            $17,$18,$19,$20,$21,$22,$23,
            ST_GeomFromText($24, 4326),
            ST_GeomFromText($25, 4326),
            $26,$27,$28
        )
        "#,
    )
    .bind(activity_id)
    .bind(user_id)
    .bind(gear_id)
    .bind(title)
    .bind(description)
    .bind(sport_type)
    .bind(visibility)
    .bind(processed.start_time)
    .bind(timezone)
    .bind(processed.elapsed_seconds)
    .bind(processed.moving_seconds)
    .bind(processed.distance_meters)
    .bind(processed.elevation_gain_meters)
    .bind(processed.elevation_loss_meters)
    .bind(processed.avg_speed_mps)
    .bind(processed.max_speed_mps)
    .bind(processed.avg_hr)
    .bind(processed.max_hr)
    .bind(processed.avg_cadence)
    .bind(processed.avg_watts)
    .bind(processed.normalized_power)
    .bind(processed.calories)
    .bind(processed.relative_effort)
    .bind(processed.route_wkt.as_deref())
    .bind(processed.public_route_wkt.as_deref())
    .bind(processed.encoded_polyline.as_deref())
    .bind(&splits)
    .bind(raw_key)
    .execute(&mut *tx)
    .await?;

    insert_streams(&mut tx, activity_id, processed).await?;
    insert_best_efforts(&mut tx, activity_id, user_id, processed).await?;

    apply_side_effects(
        &mut tx,
        user_id,
        gear_id,
        sport_type,
        processed.start_time,
        processed.distance_meters,
        processed.elevation_gain_meters,
        processed.moving_seconds as f64,
    )
    .await?;

    tx.commit().await?;
    common::activity_summary(state, activity_id).await
}

pub(crate) async fn insert_streams(
    tx: &mut Transaction<'_, Postgres>,
    activity_id: Uuid,
    processed: &PipelineOutput,
) -> Result<(), AppError> {
    let mut point_index = Vec::with_capacity(processed.points.len());
    let mut recorded_at = Vec::with_capacity(processed.points.len());
    let mut elapsed = Vec::with_capacity(processed.points.len());
    let mut lng = Vec::with_capacity(processed.points.len());
    let mut lat = Vec::with_capacity(processed.points.len());
    let mut elevation = Vec::with_capacity(processed.points.len());
    let mut speed = Vec::with_capacity(processed.points.len());
    let mut grade = Vec::with_capacity(processed.points.len());
    let mut heart_rate = Vec::with_capacity(processed.points.len());
    let mut cadence = Vec::with_capacity(processed.points.len());
    let mut watts = Vec::with_capacity(processed.points.len());
    let mut temperature = Vec::with_capacity(processed.points.len());

    for point in &processed.points {
        point_index.push(point.point_index);
        recorded_at.push(point.recorded_at.unwrap_or(processed.start_time));
        elapsed.push(point.elapsed_sec);
        lng.push(point.lng);
        lat.push(point.lat);
        elevation.push(point.elevation);
        speed.push(point.speed_mps);
        grade.push(point.grade_percent);
        heart_rate.push(point.heart_rate);
        cadence.push(point.cadence);
        watts.push(point.watts);
        temperature.push(point.temperature_c);
    }

    sqlx::query(
        r#"
        INSERT INTO activity_streams (
            activity_id, point_index, recorded_at, elapsed_sec, location,
            elevation_m, speed_mps, grade_percent, heart_rate, cadence, watts,
            temperature_c
        )
        SELECT
            $1, s.point_index, s.recorded_at, s.elapsed_sec,
            ST_SetSRID(ST_MakePoint(s.lng, s.lat), 4326)::geography,
            s.elevation, s.speed, s.grade, s.hr, s.cadence, s.watts, s.temp
        FROM UNNEST(
            $2::int[], $3::timestamptz[], $4::float8[], $5::float8[], $6::float8[],
            $7::float8[], $8::float8[], $9::float8[], $10::int[], $11::int[],
            $12::int[], $13::float8[]
        ) AS s(
            point_index, recorded_at, elapsed_sec, lng, lat, elevation, speed,
            grade, hr, cadence, watts, temp
        )
        "#,
    )
    .bind(activity_id)
    .bind(point_index)
    .bind(recorded_at)
    .bind(elapsed)
    .bind(lng)
    .bind(lat)
    .bind(elevation)
    .bind(speed)
    .bind(grade)
    .bind(heart_rate)
    .bind(cadence)
    .bind(watts)
    .bind(temperature)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub(crate) async fn update_activity_from_pipeline(
    tx: &mut Transaction<'_, Postgres>,
    activity_id: Uuid,
    processed: &PipelineOutput,
) -> Result<(), AppError> {    let splits = serde_json::to_value(&processed.splits)
        .map_err(|_| AppError::Internal("could not serialize splits".into()))?;

    sqlx::query(
        r#"
        UPDATE activities SET
            start_time = $2,
            elapsed_seconds = $3,
            moving_seconds = $4,
            distance_meters = $5,
            elevation_gain_meters = $6,
            elevation_loss_meters = $7,
            avg_speed_mps = $8,
            max_speed_mps = $9,
            avg_hr = $10,
            max_hr = $11,
            avg_cadence = $12,
            avg_watts = $13,
            normalized_power = $14,
            calories = $15,
            relative_effort = $16,
            route_geom = ST_GeomFromText($17, 4326),
            public_route_geom = ST_GeomFromText($18, 4326),
            encoded_polyline = $19,
            splits_json = $20
        WHERE id = $1
        "#,
    )
    .bind(activity_id)
    .bind(processed.start_time)
    .bind(processed.elapsed_seconds)
    .bind(processed.moving_seconds)
    .bind(processed.distance_meters)
    .bind(processed.elevation_gain_meters)
    .bind(processed.elevation_loss_meters)
    .bind(processed.avg_speed_mps)
    .bind(processed.max_speed_mps)
    .bind(processed.avg_hr)
    .bind(processed.max_hr)
    .bind(processed.avg_cadence)
    .bind(processed.avg_watts)
    .bind(processed.normalized_power)
    .bind(processed.calories)
    .bind(processed.relative_effort)
    .bind(processed.route_wkt.as_deref())
    .bind(processed.public_route_wkt.as_deref())
    .bind(processed.encoded_polyline.as_deref())
    .bind(splits)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub(crate) async fn insert_best_efforts(
    tx: &mut Transaction<'_, Postgres>,
    activity_id: Uuid,
    user_id: Uuid,
    processed: &PipelineOutput,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM activity_best_efforts WHERE activity_id = $1")
        .bind(activity_id)
        .execute(&mut **tx)
        .await?;

    for effort in &processed.best_efforts {
        sqlx::query(
            r#"
            INSERT INTO activity_best_efforts (
                activity_id, user_id, distance_meters, elapsed_seconds, achieved_at
            ) VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (activity_id, distance_meters) DO NOTHING
            "#,
        )
        .bind(activity_id)
        .bind(user_id)
        .bind(effort.distance_meters)
        .bind(effort.elapsed_seconds)
        .bind(processed.start_time)
        .execute(&mut **tx)
        .await?;
    }

    Ok(())
}

/// Rebuild a user's challenge totals from the activities that still exist. This
/// keeps progress correct when an activity is edited, moved to another sport, or
/// deleted; a simple increment/decrement is not enough for those cases.
pub(crate) async fn recompute_challenges(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> Result<(), AppError> {
    sqlx::query(
        r#"
        WITH totals AS (
            SELECT
                cp.challenge_id,
                cp.user_id,
                c.target_value,
                coalesce(sum(CASE c.metric
                    WHEN 'distance_meters' THEN a.distance_meters
                    WHEN 'elevation_gain_meters' THEN a.elevation_gain_meters
                    WHEN 'moving_seconds' THEN a.moving_seconds
                    ELSE 0
                END), 0) AS total
            FROM challenge_participants cp
            JOIN challenges c ON c.id = cp.challenge_id
            LEFT JOIN activities a
                ON a.user_id = cp.user_id
               AND (c.sport_type IS NULL OR c.sport_type = a.sport_type)
               AND a.start_time BETWEEN c.starts_at AND c.ends_at
            WHERE cp.user_id = $1
            GROUP BY cp.challenge_id, cp.user_id, c.target_value
        )
        UPDATE challenge_participants cp
        SET current_value = totals.total,
            completed_at = CASE
                WHEN totals.total >= totals.target_value
                THEN coalesce(cp.completed_at, now())
                ELSE NULL
            END
        FROM totals
        WHERE cp.challenge_id = totals.challenge_id
          AND cp.user_id = totals.user_id
        "#,
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub(crate) async fn apply_side_effects(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    gear_id: Option<Uuid>,
    sport_type: &str,
    start_time: DateTime<Utc>,
    distance_meters: f64,
    elevation_gain_meters: f64,
    moving_seconds: f64,
) -> Result<(), AppError> {
    if let Some(gear_id) = gear_id {
        sqlx::query(
            "UPDATE gear SET total_distance_m = total_distance_m + $1 WHERE id = $2 AND user_id = $3",
        )
        .bind(distance_meters)
        .bind(gear_id)
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    }

    sqlx::query(
        r#"
        UPDATE challenge_participants cp
        SET
            current_value = cp.current_value + CASE c.metric
                WHEN 'distance_meters' THEN $3
                WHEN 'elevation_gain_meters' THEN $4
                WHEN 'moving_seconds' THEN $5
                ELSE 0
            END,
            completed_at = CASE
                WHEN cp.completed_at IS NULL
                 AND cp.current_value + CASE c.metric
                        WHEN 'distance_meters' THEN $3
                        WHEN 'elevation_gain_meters' THEN $4
                        WHEN 'moving_seconds' THEN $5
                        ELSE 0
                     END >= c.target_value
                THEN now()
                ELSE cp.completed_at
            END
        FROM challenges c
        WHERE cp.challenge_id = c.id
          AND cp.user_id = $1
          AND (c.sport_type IS NULL OR c.sport_type = $2)
          AND $6 BETWEEN c.starts_at AND c.ends_at
        "#,
    )
    .bind(user_id)
    .bind(sport_type)
    .bind(distance_meters)
    .bind(elevation_gain_meters)
    .bind(moving_seconds)
    .bind(start_time)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

