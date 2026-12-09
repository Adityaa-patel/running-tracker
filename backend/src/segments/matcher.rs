use chrono::{DateTime, Duration, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    error::AppError,
    segments::leaderboard,
    state::AppState,
};

#[derive(Debug, FromRow)]
struct Candidate {
    segment_id: Uuid,
    f_start: f64,
    f_end: f64,
    coverage: f64,
    length_m: f64,
}

#[derive(Debug, FromRow)]
struct StreamSample {
    point_index: i32,
    recorded_at: DateTime<Utc>,
    heart_rate: Option<i32>,
    watts: Option<i32>,
}

struct ActivityRoute {
    user_id: Uuid,
    sport_type: String,
    samples: Vec<StreamSample>,
}

/// Match every segment crossed by an activity. The bounding box pass is done by
/// PostGIS; the 20 m endpoint checks and 92% line coverage check are what stop a
/// run on a parallel street from producing a bogus KOM.
pub async fn match_activity(state: &AppState, activity_id: Uuid) -> Result<usize, AppError> {
    let activity = load_activity(state, activity_id).await?;
    let Some(activity) = activity else {
        return Ok(0);
    };

    if activity.samples.len() < 2 {
        return Ok(0);
    }

    let previous_segments: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT segment_id FROM segment_efforts WHERE activity_id = $1",
    )
    .bind(activity_id)
    .fetch_all(&state.db)
    .await?;

    clear_activity_efforts(state, activity_id).await?;

    let candidates = sqlx::query_as::<_, Candidate>(
        r#"
        WITH route AS (
            SELECT route_geom
            FROM activities
            WHERE id = $1 AND route_geom IS NOT NULL
        ),
        nearby AS (
            SELECT
                s.id AS segment_id,
                s.segment_geom,
                r.route_geom,
                ST_LineLocatePoint(r.route_geom, s.start_point::geometry) AS f_start,
                ST_LineLocatePoint(r.route_geom, s.end_point::geometry) AS f_end
            FROM segments s
            CROSS JOIN route r
            WHERE s.sport_type = $2
              AND s.segment_geom && ST_Expand(r.route_geom, 0.0005)
              AND ST_DWithin(r.route_geom::geography, s.start_point, 20)
              AND ST_DWithin(r.route_geom::geography, s.end_point, 20)
        ),
        ridden AS (
            SELECT
                segment_id,
                segment_geom,
                ST_LineSubstring(route_geom, f_start, f_end) AS ride_geom
            FROM nearby
            WHERE f_start < f_end
        ),
        measured AS (
            SELECT
                segment_id,
                ST_Length(ride_geom::geography) AS length_m,
                ST_Length(
                    ST_Intersection(
                        ride_geom,
                        ST_Buffer(segment_geom::geography, 20)::geometry
                    )::geography
                ) AS covered_m
            FROM ridden
        )
        SELECT
            segment_id,
            CASE WHEN length_m > 0 THEN covered_m / length_m ELSE 0 END AS coverage,
            length_m
        FROM measured
        "#,
    )
    .bind(activity_id)
    .bind(&activity.sport_type)
    .fetch_all(&state.db)
    .await?;

    let mut matched = 0usize;
    let mut affected_segments = previous_segments;

    for candidate in candidates {
        if candidate.coverage < 0.92 || candidate.length_m < 25.0 {
            continue;
        }

        let Some((start_index, end_index, start_time, end_time)) =
            interpolate_indices(&activity.samples, candidate.f_start, candidate.f_end)
        else {
            continue;
        };

        let elapsed = (end_time - start_time).num_milliseconds() as f64 / 1000.0;
        if elapsed <= 1.0 {
            continue;
        }

        let avg_hr = average_hr(&activity.samples, start_index, end_index);
        let avg_watts = average_watts(&activity.samples, start_index, end_index);
        let avg_speed = if elapsed > 0.0 {
            candidate.length_m / elapsed
        } else {
            0.0
        };

        let previous_best: Option<(Uuid, f64)> = sqlx::query_as(
            r#"
            SELECT user_id, elapsed_seconds
            FROM segment_efforts
            WHERE segment_id = $1
            ORDER BY elapsed_seconds ASC
            LIMIT 1
            "#,
        )
        .bind(candidate.segment_id)
        .fetch_optional(&state.db)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO segment_efforts (
                segment_id, activity_id, user_id, start_index, end_index,
                elapsed_seconds, avg_speed_mps, avg_watts, avg_hr, achieved_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            ON CONFLICT (segment_id, activity_id, start_index) DO UPDATE SET
                end_index = EXCLUDED.end_index,
                elapsed_seconds = EXCLUDED.elapsed_seconds,
                avg_speed_mps = EXCLUDED.avg_speed_mps,
                avg_watts = EXCLUDED.avg_watts,
                avg_hr = EXCLUDED.avg_hr,
                achieved_at = EXCLUDED.achieved_at
            "#,
        )
        .bind(candidate.segment_id)
        .bind(activity_id)
        .bind(activity.user_id)
        .bind(start_index)
        .bind(end_index)
        .bind(elapsed)
        .bind(avg_speed)
        .bind(avg_watts)
        .bind(avg_hr)
        .bind(end_time)
        .execute(&state.db)
        .await?;

        sqlx::query(
            r#"
            WITH ranked AS (
                SELECT id, ROW_NUMBER() OVER (ORDER BY elapsed_seconds ASC) AS rank
                FROM segment_efforts
                WHERE segment_id = $1 AND user_id = $2
            )
            UPDATE segment_efforts e
            SET pr_rank = CASE WHEN r.rank <= 3 THEN r.rank::int ELSE NULL END
            FROM ranked r
            WHERE e.id = r.id
            "#,
        )
        .bind(candidate.segment_id)
        .bind(activity.user_id)
        .execute(&state.db)
        .await?;

        let change = leaderboard::record_effort(
            &state.redis,
            candidate.segment_id,
            activity.user_id,
            elapsed,
        )
        .await?;

        if change.is_kom {
            if let Some((previous_user, _)) = previous_best {
                if previous_user != activity.user_id {
                    notify_kom(state, previous_user, candidate.segment_id, activity.user_id, elapsed)
                        .await?;
                }
            }
        }

        affected_segments.push(candidate.segment_id);
        matched += 1;
    }

    if !affected_segments.is_empty() {
        refresh_segment_rankings(state, &affected_segments).await?;
    }

    Ok(matched)
}

/// Recompute the KOM flag and Redis sorted set for the given segments. Used after
/// matching a new activity and after deleting one, so the board cannot keep a
/// time that no longer exists in Postgres.
pub async fn refresh_segment_rankings(
    state: &AppState,
    segment_ids: &[Uuid],
) -> Result<(), AppError> {
    if segment_ids.is_empty() {
        return Ok(());
    }

    let mut ids = segment_ids.to_vec();
    ids.sort_unstable();
    ids.dedup();

    sqlx::query(
        r#"
        UPDATE segment_efforts e
        SET is_kom = FALSE
        WHERE e.segment_id = ANY($1)
        "#,
    )
    .bind(&ids)
    .execute(&state.db)
    .await?;

    sqlx::query(
        r#"
        WITH best AS (
            SELECT DISTINCT ON (segment_id) id
            FROM segment_efforts
            WHERE segment_id = ANY($1)
            ORDER BY segment_id, elapsed_seconds ASC
        )
        UPDATE segment_efforts e
        SET is_kom = TRUE
        FROM best
        WHERE e.id = best.id
        "#,
    )
    .bind(&ids)
    .execute(&state.db)
    .await?;

    for segment_id in ids {
        leaderboard::rebuild(&state.redis, &state.db, segment_id).await?;
    }

    Ok(())
}

async fn load_activity(
    state: &AppState,
    activity_id: Uuid,
) -> Result<Option<ActivityRoute>, AppError> {
    let row: Option<(Uuid, String, Option<String>)> = sqlx::query_as(
        "SELECT user_id, sport_type, ST_AsText(route_geom) FROM activities WHERE id = $1",
    )
    .bind(activity_id)
    .fetch_optional(&state.db)
    .await?;

    let Some((user_id, sport_type, Some(_route_wkt))) = row else {
        return Ok(None);
    };

    let samples = sqlx::query_as::<_, StreamSample>(
        r#"
        SELECT point_index, recorded_at, heart_rate, watts
        FROM activity_streams
        WHERE activity_id = $1
        ORDER BY point_index ASC
        "#,
    )
    .bind(activity_id)
    .fetch_all(&state.db)
    .await?;

    Ok(Some(ActivityRoute {
        user_id,
        sport_type,
        samples,
    }))
}

fn interpolate_indices(
    samples: &[StreamSample],
    f_start: f64,
    f_end: f64,
) -> Option<(i32, i32, DateTime<Utc>, DateTime<Utc>)> {
    if samples.len() < 2 {
        return None;
    }

    let last = (samples.len() - 1) as f64;
    let start_position = (f_start.clamp(0.0, 1.0) * last).clamp(0.0, last);
    let end_position = (f_end.clamp(0.0, 1.0) * last).clamp(0.0, last);

    let start_index = start_position.floor() as usize;
    let end_index = end_position.floor() as usize;
    if start_index >= end_index || end_index >= samples.len() {
        return None;
    }

    let start_time = interpolate_time(
        &samples[start_index],
        &samples[start_index + 1],
        start_position - start_index as f64,
    );
    let end_time = interpolate_time(
        &samples[end_index],
        &samples[end_index + 1],
        end_position - end_index as f64,
    );

    Some((
        samples[start_index].point_index,
        samples[end_index].point_index,
        start_time,
        end_time,
    ))
}

fn interpolate_time(
    left: &StreamSample,
    right: &StreamSample,
    ratio: f64,
) -> DateTime<Utc> {
    let span = (right.recorded_at - left.recorded_at).num_milliseconds();
    left.recorded_at + Duration::milliseconds((span as f64 * ratio).round() as i64)
}

fn average_hr(samples: &[StreamSample], start: i32, end: i32) -> Option<i32> {
    let values: Vec<i32> = samples
        .iter()
        .filter(|sample| sample.point_index >= start && sample.point_index <= end)
        .filter_map(|sample| sample.heart_rate)
        .collect();
    average(values)
}

fn average_watts(samples: &[StreamSample], start: i32, end: i32) -> Option<i32> {
    let values: Vec<i32> = samples
        .iter()
        .filter(|sample| sample.point_index >= start && sample.point_index <= end)
        .filter_map(|sample| sample.watts)
        .collect();
    average(values)
}

fn average(values: Vec<i32>) -> Option<i32> {
    if values.is_empty() {
        None
    } else {
        Some((values.iter().sum::<i32>() as f64 / values.len() as f64).round() as i32)
    }
}

async fn notify_kom(
    state: &AppState,
    previous_user: Uuid,
    segment_id: Uuid,
    new_user: Uuid,
    elapsed: f64,
) -> Result<(), AppError> {
    let payload = serde_json::json!({
        "kind": "kom_lost",
        "segment_id": segment_id,
        "new_holder": new_user,
        "elapsed_seconds": elapsed,
    });

    sqlx::query(
        "INSERT INTO notifications (user_id, kind, payload) VALUES ($1, 'kom_lost', $2)",
    )
    .bind(previous_user)
    .bind(&payload)
    .execute(&state.db)
    .await?;

    let mut connection = state.redis.clone();
    let _: i64 = redis::cmd("PUBLISH")
        .arg(format!("notifications:{previous_user}"))
        .arg(payload.to_string())
        .query_async(&mut connection)
        .await?;

    Ok(())
}

/// Segment creation can backfill the same activity multiple times while the user
/// adjusts the start/end handles. This helper removes previous matches first so
/// the effort table never accumulates stale copies.
pub async fn clear_activity_efforts(
    state: &AppState,
    activity_id: Uuid,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM segment_efforts WHERE activity_id = $1")
        .bind(activity_id)
        .execute(&state.db)
        .await?;
    Ok(())
}
