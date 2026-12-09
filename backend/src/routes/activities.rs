use axum::{
    body::Body,
    extract::{Multipart, Path, State},
    http::{header, HeaderMap, HeaderValue, Response, StatusCode},
    response::{IntoResponse, Response as AxumResponse},
    Json,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::{DateTime, Utc};
use rand::RngCore;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::{AuthUser, OptionalUser},
    error::AppError,
    ingest::{
        apply_side_effects, insert_best_efforts, insert_processed_activity, insert_streams,
        recompute_challenges, update_activity_from_pipeline,
    },
    models::{ActivityDetail, ActivitySummary, EffortView},
    routes::common,
    segments::matcher,
    state::AppState,
    telemetry::{
        export::{self, GpxPoint},
        parser,
        process, RawPoint, TelemetryError,
    },
};

const SPORTS: &[&str] = &[
    "run", "trail_run", "ride", "gravel_ride", "mtb", "hike", "walk", "swim",
];

#[derive(Debug, Deserialize)]
pub struct ManualActivityRequest {
    pub title: String,
    pub description: Option<String>,
    pub sport_type: String,
    pub visibility: Option<String>,
    pub start_time: DateTime<Utc>,
    pub elapsed_seconds: i32,
    pub moving_seconds: Option<i32>,
    pub distance_meters: f64,
    pub elevation_gain_meters: Option<f64>,
    pub elevation_loss_meters: Option<f64>,
    pub gear_id: Option<Uuid>,
    pub timezone: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateActivityRequest {
    pub title: Option<String>,
    pub description: Option<String>,
    pub sport_type: Option<String>,
    pub visibility: Option<String>,
    pub gear_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct LiveStartRequest {
    pub sport_type: String,
    pub title: Option<String>,
    pub visibility: Option<String>,
}

pub async fn upload(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    mut multipart: Multipart,
) -> Result<Json<ActivitySummary>, AppError> {
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut file_name = String::from("activity.gpx");
    let mut title: Option<String> = None;
    let mut sport_type = String::from("run");
    let mut visibility: Option<String> = None;
    let mut gear_id: Option<Uuid> = None;
    let mut description: Option<String> = None;
    let mut timezone = String::from("UTC");

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::bad_request(format!("bad multipart upload: {err}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        match name.as_str() {
            "file" => {
                if let Some(name) = field.file_name() {
                    file_name = name.to_string();
                }
                file_bytes = Some(
                    field
                        .bytes()
                        .await
                        .map_err(|err| AppError::bad_request(format!("could not read file: {err}")))?
                        .to_vec(),
                );
            }
            "title" => title = Some(field.text().await.map_err(bad_field)?),
            "description" => description = Some(field.text().await.map_err(bad_field)?),
            "sport_type" => sport_type = field.text().await.map_err(bad_field)?,
            "visibility" => visibility = Some(field.text().await.map_err(bad_field)?),
            "timezone" => timezone = field.text().await.map_err(bad_field)?,
            "gear_id" => {
                let value = field.text().await.map_err(bad_field)?;
                if !value.trim().is_empty() {
                    gear_id = Some(
                        Uuid::parse_str(&value)
                            .map_err(|_| AppError::bad_request("gear_id is not a UUID"))?,
                    );
                }
            }
            _ => {}
        }
    }

    let bytes = file_bytes.ok_or_else(|| AppError::bad_request("missing file field"))?;
    let extension = file_name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .ok_or_else(|| AppError::bad_request("file needs a .gpx or .fit extension"))?;

    if !matches!(extension.as_str(), "gpx" | "fit") {
        return Err(AppError::bad_request("only .gpx and .fit files are supported"));
    }
    if !SPORTS.contains(&sport_type.as_str()) {
        return Err(AppError::bad_request("unknown sport_type"));
    }
    validate_visibility(visibility.as_deref())?;

    let raw_points = parser::parse_file(&bytes, &extension).map_err(telemetry_error)?;
    let user = common::user_by_id(&state, user_id).await?;
    let zone = common::privacy_zone(&user);
    let processed = process(
        raw_points,
        &sport_type,
        zone.as_ref(),
        user.weight_kg.unwrap_or(70.0),
        user.max_hr,
    )
    .map_err(telemetry_error)?;

    let title = title
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| default_title(&file_name));
    let title = trim_title(&title)?;
    let visibility = visibility.unwrap_or_else(|| user.privacy_default.clone());
    let activity_id = Uuid::new_v4();
    let raw_key = format!("raw-telemetry/{user_id}/{activity_id}.{extension}");
    let content_type = if extension == "fit" {
        "application/octet-stream"
    } else {
        "application/gpx+xml"
    };

    state
        .storage
        .put(&raw_key, bytes, content_type)
        .await?;

    let gear_id = resolve_gear(&state, user_id, gear_id, &sport_type).await?;
    let summary = insert_processed_activity(
        &state,
        user_id,
        activity_id,
        gear_id,
        &title,
        description.as_deref(),
        &sport_type,
        &visibility,
        &timezone,
        &processed,
        Some(&raw_key),
    )
    .await?;

    let _ = state.matcher_tx.send(activity_id).await;
    Ok(Json(summary))
}

pub async fn manual(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Json(body): Json<ManualActivityRequest>,
) -> Result<Json<ActivitySummary>, AppError> {
    if !SPORTS.contains(&body.sport_type.as_str()) {
        return Err(AppError::bad_request("unknown sport_type"));
    }
    validate_visibility(body.visibility.as_deref())?;
    if body.distance_meters < 0.0 || body.elapsed_seconds < 0 {
        return Err(AppError::bad_request("distance and duration cannot be negative"));
    }

    let title = trim_title(&body.title)?;
    let user = common::user_by_id(&state, user_id).await?;
    let visibility = body
        .visibility
        .unwrap_or_else(|| user.privacy_default.clone());
    let moving_seconds = body.moving_seconds.unwrap_or(body.elapsed_seconds).clamp(0, body.elapsed_seconds);
    let avg_speed = if moving_seconds > 0 {
        body.distance_meters / moving_seconds as f64
    } else {
        0.0
    };
    let gear_id = resolve_gear(&state, user_id, body.gear_id, &body.sport_type).await?;
    let activity_id = Uuid::new_v4();

    let elevation_gain = body.elevation_gain_meters.unwrap_or(0.0);
    let elevation_loss = body.elevation_loss_meters.unwrap_or(0.0);

    let mut tx = state.db.begin().await?;
    sqlx::query(
        r#"
        INSERT INTO activities (
            id, user_id, gear_id, title, description, sport_type, visibility,
            start_time, timezone, elapsed_seconds, moving_seconds, distance_meters,
            elevation_gain_meters, elevation_loss_meters, avg_speed_mps, max_speed_mps,
            avg_hr, max_hr, avg_cadence, avg_watts, normalized_power, calories,
            relative_effort, splits_json
        ) VALUES (
            $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,
            $17,$18,$19,$20,$21,$22,$23,'[]'::jsonb
        )
        "#,
    )
    .bind(activity_id)
    .bind(user_id)
    .bind(gear_id)
    .bind(&title)
    .bind(body.description.as_deref())
    .bind(&body.sport_type)
    .bind(&visibility)
    .bind(body.start_time)
    .bind(body.timezone.as_deref().unwrap_or("UTC"))
    .bind(body.elapsed_seconds)
    .bind(moving_seconds)
    .bind(body.distance_meters)
    .bind(elevation_gain)
    .bind(elevation_loss)
    .bind(avg_speed)
    .bind(avg_speed)
    .bind(None::<i32>)
    .bind(None::<i32>)
    .bind(None::<i32>)
    .bind(None::<i32>)
    .bind(None::<i32>)
    .bind(None::<i32>)
    .bind(None::<i32>)
    .execute(&mut *tx)
    .await?;

    apply_side_effects(
        &mut tx,
        user_id,
        gear_id,
        &body.sport_type,
        body.start_time,
        body.distance_meters,
        elevation_gain,
        moving_seconds as f64,
    )
    .await?;

    tx.commit().await?;
    Ok(Json(common::activity_summary(&state, activity_id).await?))
}

pub async fn detail(
    State(state): State<AppState>,
    OptionalUser(viewer): OptionalUser,
    Path(activity_id): Path<Uuid>,
) -> Result<Json<ActivityDetail>, AppError> {
    let summary = common::activity_summary(&state, activity_id).await?;
    let owner = viewer == Some(summary.user_id);
    if !common::can_view(&state, viewer, summary.user_id, &summary.visibility).await? {
        return Err(AppError::NotFound);
    }

    let mut streams = common::streams(&state, activity_id).await?;
    if !owner {
        let owner_user = common::user_by_id(&state, summary.user_id).await?;
        let zone = common::privacy_zone(&owner_user);
        streams = common::clip_streams(&streams, zone.as_ref());
    }

    let efforts = sqlx::query_as::<_, EffortView>(
        r#"
        SELECT
            e.id, e.segment_id, s.name AS segment_name, e.elapsed_seconds,
            e.avg_speed_mps, e.avg_watts, e.avg_hr, e.pr_rank, e.is_kom,
            e.achieved_at
        FROM segment_efforts e
        JOIN segments s ON s.id = e.segment_id
        WHERE e.activity_id = $1
        ORDER BY e.achieved_at ASC
        "#,
    )
    .bind(activity_id)
    .fetch_all(&state.db)
    .await?;

    let (kudos_count, comment_count, has_kudos) =
        common::activity_counts(&state, activity_id, viewer).await?;

    let photos = sqlx::query_as::<_, crate::models::Photo>(
        r#"
        SELECT id, activity_id, url, caption, created_at
        FROM activity_photos
        WHERE activity_id = $1
        ORDER BY created_at ASC
        "#,
    )
    .bind(activity_id)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(ActivityDetail {
        activity: summary,
        streams,
        efforts,
        photos,
        kudos_count,
        comment_count,
        has_kudos,
        is_owner: owner,
    }))
}

pub async fn update(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(activity_id): Path<Uuid>,
    Json(body): Json<UpdateActivityRequest>,
) -> Result<Json<ActivitySummary>, AppError> {
    validate_visibility(body.visibility.as_deref())?;
    if let Some(sport) = body.sport_type.as_deref() {
        if !SPORTS.contains(&sport) {
            return Err(AppError::bad_request("unknown sport_type"));
        }
    }

    let title = match body.title {
        Some(title) => Some(trim_title(&title)?),
        None => None,
    };

    let current: Option<(Option<Uuid>, f64)> = sqlx::query_as(
        "SELECT gear_id, distance_meters FROM activities WHERE id = $1 AND user_id = $2",
    )
    .bind(activity_id)
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?;

    let Some((old_gear, distance_meters)) = current else {
        return Err(AppError::NotFound);
    };

    let new_gear = body.gear_id;
    if let Some(gear_id) = new_gear {
        if Some(gear_id) != old_gear {
            let valid: Option<(Uuid,)> = sqlx::query_as(
                "SELECT id FROM gear WHERE id = $1 AND user_id = $2 AND NOT retired",
            )
            .bind(gear_id)
            .bind(user_id)
            .fetch_optional(&state.db)
            .await?;
            if valid.is_none() {
                return Err(AppError::bad_request(
                    "gear does not belong to you or is retired",
                ));
            }
        }
    }

    let mut tx = state.db.begin().await?;
    sqlx::query(
        r#"
        UPDATE activities SET
            title = coalesce($1, title),
            description = CASE WHEN $2::text IS NULL THEN description WHEN $2 = '' THEN NULL ELSE $2 END,
            sport_type = coalesce($3, sport_type),
            visibility = coalesce($4, visibility),
            gear_id = coalesce($5, gear_id)
        WHERE id = $6 AND user_id = $7
        "#,
    )
    .bind(title)
    .bind(body.description)
    .bind(body.sport_type)
    .bind(body.visibility)
    .bind(new_gear)
    .bind(activity_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    if let Some(gear_id) = new_gear {
        if Some(gear_id) != old_gear {
            if let Some(old_gear) = old_gear {
                sqlx::query(
                    "UPDATE gear SET total_distance_m = GREATEST(0, total_distance_m - $1) WHERE id = $2 AND user_id = $3",
                )
                .bind(distance_meters)
                .bind(old_gear)
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
            }
            sqlx::query(
                "UPDATE gear SET total_distance_m = total_distance_m + $1 WHERE id = $2 AND user_id = $3",
            )
            .bind(distance_meters)
            .bind(gear_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        }
    }

    recompute_challenges(&mut tx, user_id).await?;
    tx.commit().await?;
    Ok(Json(common::activity_summary(&state, activity_id).await?))
}

pub async fn delete_activity(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(activity_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let affected_segments: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT segment_id FROM segment_efforts WHERE activity_id = $1",
    )
    .bind(activity_id)
    .fetch_all(&state.db)
    .await?;

    let mut tx = state.db.begin().await?;
    let row: Option<(Option<Uuid>, f64, Option<String>)> = sqlx::query_as(
        r#"
        DELETE FROM activities
        WHERE id = $1 AND user_id = $2
        RETURNING gear_id, distance_meters, raw_file_key
        "#,
    )
    .bind(activity_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((gear_id, distance, raw_key)) = row else {
        return Err(AppError::NotFound);
    };

    if let Some(gear_id) = gear_id {
        sqlx::query(
            "UPDATE gear SET total_distance_m = GREATEST(0, total_distance_m - $1) WHERE id = $2 AND user_id = $3",
        )
        .bind(distance)
        .bind(gear_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    }

    recompute_challenges(&mut tx, user_id).await?;
    tx.commit().await?;

    if let Some(key) = raw_key {
        if let Err(err) = state.storage.delete(&key).await {
            tracing::warn!(%err, %activity_id, "could not delete raw telemetry file");
        }
    }

    if !affected_segments.is_empty() {
        if let Err(err) = matcher::refresh_segment_rankings(&state, &affected_segments).await {
            tracing::warn!(%err, %activity_id, "could not refresh segment rankings after delete");
        }
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn export_gpx(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(activity_id): Path<Uuid>,
) -> Result<AxumResponse, AppError> {
    let summary = common::activity_summary(&state, activity_id).await?;
    if summary.user_id != user_id {
        return Err(AppError::Forbidden);
    }

    let (raw_key,): (Option<String>,) =
        sqlx::query_as("SELECT raw_file_key FROM activities WHERE id = $1")
            .bind(activity_id)
            .fetch_one(&state.db)
            .await?;

    let (bytes, content_type, filename) = if let Some(key) = raw_key {
        let bytes = state.storage.get(&key).await?;
        let extension = key.rsplit('.').next().unwrap_or("gpx");
        let content_type = if extension == "fit" {
            "application/octet-stream"
        } else {
            "application/gpx+xml"
        };
        (bytes, content_type.to_string(), format!("{activity_id}.{extension}"))
    } else {
        let streams = common::streams(&state, activity_id).await?;
        let points = streams
            .into_iter()
            .map(|point| GpxPoint {
                lat: point.lat,
                lng: point.lng,
                elevation: point.elevation_m,
                time: point.recorded_at,
                heart_rate: point.heart_rate,
                cadence: point.cadence,
                watts: point.watts,
            })
            .collect::<Vec<_>>();
        let gpx = export::render(&summary.title, &points);
        (gpx.into_bytes(), "application/gpx+xml".to_string(), format!("{activity_id}.gpx"))
    };

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&content_type)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
            .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
    );

    let response = Response::builder()
        .status(StatusCode::OK)
        .body(Body::from(bytes))
        .map_err(|_| AppError::Internal("could not build export response".into()))?;
    let mut response = response;
    *response.headers_mut() = headers;
    Ok(response)
}

pub async fn live_start(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Json(body): Json<LiveStartRequest>,
) -> Result<Json<Value>, AppError> {
    if !SPORTS.contains(&body.sport_type.as_str()) {
        return Err(AppError::bad_request("unknown sport_type"));
    }
    validate_visibility(body.visibility.as_deref())?;

    let user = common::user_by_id(&state, user_id).await?;
    let visibility = body
        .visibility
        .unwrap_or_else(|| user.privacy_default.clone());
    let title = body
        .title
        .as_deref()
        .map(trim_title)
        .transpose()?
        .unwrap_or_else(|| "Live activity".to_string());
    let activity_id = Uuid::new_v4();
    let session_id = Uuid::new_v4();
    let mut token_bytes = [0u8; 24];
    rand::rngs::OsRng.fill_bytes(&mut token_bytes);
    let beacon_token = URL_SAFE_NO_PAD.encode(token_bytes);

    let mut tx = state.db.begin().await?;
    sqlx::query(
        r#"
        INSERT INTO activities (
            id, user_id, title, sport_type, visibility, start_time,
            elapsed_seconds, moving_seconds, distance_meters,
            elevation_gain_meters, elevation_loss_meters, avg_speed_mps, max_speed_mps
        ) VALUES ($1,$2,$3,$4,$5,now(),0,0,0,0,0,0,0)
        "#,
    )
    .bind(activity_id)
    .bind(user_id)
    .bind(&title)
    .bind(&body.sport_type)
    .bind(&visibility)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO live_sessions (id, activity_id, user_id, beacon_token)
        VALUES ($1, $2, $3, $4)
        "#,
    )
    .bind(session_id)
    .bind(activity_id)
    .bind(user_id)
    .bind(&beacon_token)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(Json(json!({
        "activity_id": activity_id,
        "beacon_token": beacon_token,
        "websocket": format!("/api/v1/activities/live/{activity_id}/stream"),
        "beacon_path": format!("/beacon/{beacon_token}")
    })))
}

pub async fn live_finish(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(activity_id): Path<Uuid>,
) -> Result<Json<ActivitySummary>, AppError> {
    let session: Option<(Uuid, String)> = sqlx::query_as(
        r#"
        SELECT id, beacon_token
        FROM live_sessions
        WHERE activity_id = $1 AND user_id = $2 AND status = 'active'
        "#,
    )
    .bind(activity_id)
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?;

    let Some((session_id, beacon_token)) = session else {
        return Err(AppError::NotFound);
    };

    let summary = common::activity_summary(&state, activity_id).await?;
    let streams = common::streams(&state, activity_id).await?;
    if streams.len() < 2 {
        return Err(AppError::bad_request("not enough points to finish this activity"));
    }

    let raw_points = streams
        .iter()
        .map(|point| RawPoint {
            lat: point.lat,
            lng: point.lng,
            elevation: point.elevation_m,
            time: Some(point.recorded_at),
            heart_rate: point.heart_rate,
            cadence: point.cadence,
            watts: point.watts,
            temperature_c: point.temperature_c,
            device_speed_mps: point.speed_mps,
            accuracy_m: None,
        })
        .collect::<Vec<_>>();

    let user = common::user_by_id(&state, user_id).await?;
    let zone = common::privacy_zone(&user);
    let processed = process(
        raw_points,
        &summary.sport_type,
        zone.as_ref(),
        user.weight_kg.unwrap_or(70.0),
        user.max_hr,
    )
    .map_err(telemetry_error)?;

    let gear_id = resolve_gear(&state, user_id, summary.gear_id, &summary.sport_type).await?;

    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM activity_streams WHERE activity_id = $1")
        .bind(activity_id)
        .execute(&mut *tx)
        .await?;

    insert_streams(&mut tx, activity_id, &processed).await?;
    update_activity_from_pipeline(&mut tx, activity_id, &processed).await?;
    insert_best_efforts(&mut tx, activity_id, user_id, &processed).await?;
    if gear_id.is_some() {
        sqlx::query("UPDATE activities SET gear_id = $2 WHERE id = $1")
            .bind(activity_id)
            .bind(gear_id)
            .execute(&mut *tx)
            .await?;
    }

    sqlx::query(
        "UPDATE live_sessions SET status = 'finished', finished_at = now() WHERE id = $1",
    )
    .bind(session_id)
    .execute(&mut *tx)
    .await?;

    apply_side_effects(
        &mut tx,
        user_id,
        gear_id,
        &summary.sport_type,
        processed.start_time,
        processed.distance_meters,
        processed.elevation_gain_meters,
        processed.moving_seconds as f64,
    )
    .await?;

    tx.commit().await?;

    let mut redis = state.redis.clone();
    let _: i64 = redis::cmd("PUBLISH")
        .arg(format!("beacon:{beacon_token}"))
        .arg(json!({ "type": "finished", "activity_id": activity_id }).to_string())
        .query_async(&mut redis)
        .await?;

    let _ = state.matcher_tx.send(activity_id).await;
    Ok(Json(common::activity_summary(&state, activity_id).await?))
}

async fn resolve_gear(
    state: &AppState,
    user_id: Uuid,
    requested: Option<Uuid>,
    sport_type: &str,
) -> Result<Option<Uuid>, AppError> {
    if let Some(gear_id) = requested {
        let valid: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM gear WHERE id = $1 AND user_id = $2 AND NOT retired",
        )
        .bind(gear_id)
        .bind(user_id)
        .fetch_optional(&state.db)
        .await?;
        if valid.is_none() {
            return Err(AppError::bad_request("gear does not belong to you or is retired"));
        }
        return Ok(Some(gear_id));
    }

    let gear_type = if matches!(sport_type, "run" | "trail_run" | "hike" | "walk") {
        "shoes"
    } else if matches!(sport_type, "ride" | "gravel_ride" | "mtb") {
        "bike"
    } else {
        return Ok(None);
    };

    let default: Option<(Uuid,)> = sqlx::query_as(
        r#"
        SELECT id FROM gear
        WHERE user_id = $1 AND gear_type = $2 AND is_default AND NOT retired
        LIMIT 1
        "#,
    )
    .bind(user_id)
    .bind(gear_type)
    .fetch_optional(&state.db)
    .await?;

    Ok(default.map(|row| row.0))
}

fn default_title(file_name: &str) -> String {
    let stem = file_name
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(file_name);
    stem.replace(['_', '-'], " ").trim().to_string()
}

fn trim_title(title: &str) -> Result<String, AppError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::bad_request("title is required"));
    }
    if title.chars().count() > 140 {
        return Err(AppError::bad_request("title must be 140 characters or fewer"));
    }
    Ok(title.to_string())
}

fn validate_visibility(visibility: Option<&str>) -> Result<(), AppError> {
    if let Some(visibility) = visibility {
        if !matches!(visibility, "public" | "followers" | "private") {
            return Err(AppError::bad_request("visibility must be public, followers, or private"));
        }
    }
    Ok(())
}

fn bad_field(err: axum::extract::multipart::MultipartError) -> AppError {
    AppError::bad_request(format!("could not read form field: {err}"))
}

fn telemetry_error(err: TelemetryError) -> AppError {
    match err {
        TelemetryError::NotEnoughPoints => {
            AppError::bad_request("the activity needs at least two GPS points")
        }
        TelemetryError::InvalidCoordinates => {
            AppError::bad_request("the activity contains invalid coordinates")
        }
        TelemetryError::Parse(message) => AppError::bad_request(message),
    }
}
