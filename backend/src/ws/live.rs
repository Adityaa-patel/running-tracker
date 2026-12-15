use std::time::Duration;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::HeaderMap,
    response::Response,
};
use chrono::{DateTime, Utc};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{cookie_value, tokens},
    error::AppError,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct SocketQuery {
    pub token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LivePoint {
    lat: f64,
    lng: f64,
    elevation: Option<f64>,
    heart_rate: Option<i32>,
    cadence: Option<i32>,
    watts: Option<i32>,
    temperature_c: Option<f64>,
    speed_mps: Option<f64>,
    accuracy_m: Option<f64>,
    battery_level: Option<f64>,
    recorded_at: Option<DateTime<Utc>>,
}

pub async fn activity_socket(
    State(state): State<AppState>,
    Path(activity_id): Path<Uuid>,
    Query(query): Query<SocketQuery>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, AppError> {
    let token = query
        .token
        .or_else(|| cookie_value(&headers, "access_token"))
        .ok_or(AppError::Unauthorized)?;
    let user_id = tokens::decode_access(&token, &state.config.jwt_secret)?;

    let session: Option<(String, DateTime<Utc>, Option<DateTime<Utc>>)> = sqlx::query_as(
        r#"
        SELECT ls.beacon_token, a.start_time, ls.last_point_at
        FROM live_sessions ls
        JOIN activities a ON a.id = ls.activity_id
        WHERE ls.activity_id = $1
          AND ls.user_id = $2
          AND ls.status = 'active'
        "#,
    )
    .bind(activity_id)
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?;

    let Some((beacon_token, start_time, last_point_at)) = session else {
        return Err(AppError::NotFound);
    };

    let next_index: i32 = sqlx::query_scalar(
        "SELECT coalesce(max(point_index), -1) + 1 FROM activity_streams WHERE activity_id = $1",
    )
    .bind(activity_id)
    .fetch_one(&state.db)
    .await?;

    let socket_state = state.clone();
    Ok(upgrade.on_upgrade(move |socket| async move {
        let _ = run_socket(
            socket,
            socket_state,
            activity_id,
            start_time,
            last_point_at,
            beacon_token,
            next_index,
        )
        .await;
    }))
}

#[allow(clippy::too_many_arguments)]
async fn run_socket(
    socket: WebSocket,
    state: AppState,
    activity_id: Uuid,
    start_time: DateTime<Utc>,
    last_point_at: Option<DateTime<Utc>>,
    beacon_token: String,
    mut next_index: i32,
) -> Result<(), AppError> {
    let (mut sender, mut receiver) = socket.split();
    let mut ticker = tokio::time::interval(Duration::from_secs(25));
    let mut last_recorded = last_point_at.unwrap_or(start_time);

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                if sender.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
            message = receiver.next() => {
                let Some(message) = message else { break; };
                match message {
                    Ok(Message::Text(text)) => {
                        let point: LivePoint = match serde_json::from_str(&text) {
                            Ok(point) => point,
                            Err(err) => {
                                let _ = sender.send(Message::Text(
                                    json!({ "type": "error", "message": err.to_string() }).to_string().into()
                                )).await;
                                continue;
                            }
                        };

                        if !point.lat.is_finite() || !point.lng.is_finite() {
                            continue;
                        }
                        if point.accuracy_m.unwrap_or(0.0) > 30.0 {
                            continue;
                        }

                        let recorded_at = point.recorded_at.unwrap_or_else(Utc::now);
                        let recorded_at = if recorded_at < last_recorded {
                            last_recorded
                        } else {
                            recorded_at
                        };
                        last_recorded = recorded_at;
                        let elapsed = (recorded_at - start_time).num_milliseconds().max(0) as f64 / 1000.0;

                        let result = sqlx::query(
                            r#"
                            INSERT INTO activity_streams (
                                activity_id, point_index, recorded_at, elapsed_sec,
                                location, elevation_m, speed_mps, heart_rate, cadence,
                                watts, temperature_c
                            ) VALUES (
                                $1, $2, $3, $4,
                                ST_SetSRID(ST_MakePoint($5, $6), 4326)::geography,
                                $7, $8, $9, $10, $11, $12
                            )
                            ON CONFLICT DO NOTHING
                            "#,
                        )
                        .bind(activity_id)
                        .bind(next_index)
                        .bind(recorded_at)
                        .bind(elapsed)
                        .bind(point.lng)
                        .bind(point.lat)
                        .bind(point.elevation)
                        .bind(point.speed_mps)
                        .bind(point.heart_rate)
                        .bind(point.cadence)
                        .bind(point.watts)
                        .bind(point.temperature_c)
                        .execute(&state.db)
                        .await;

                        if let Err(err) = result {
                            tracing::error!(%err, %activity_id, "live point insert failed");
                            let _ = sender.send(Message::Text(
                                json!({ "type": "error", "message": "could not store point" }).to_string().into()
                            )).await;
                            continue;
                        }

                        let _ = sqlx::query(
                            "UPDATE live_sessions SET last_point_at = now() WHERE activity_id = $1",
                        )
                        .bind(activity_id)
                        .execute(&state.db)
                        .await;

                        let payload = json!({
                            "type": "point",
                            "activity_id": activity_id,
                            "point_index": next_index,
                            "lat": point.lat,
                            "lng": point.lng,
                            "elapsed_sec": elapsed,
                            "elevation_m": point.elevation,
                            "speed_mps": point.speed_mps,
                            "heart_rate": point.heart_rate,
                            "battery_level": point.battery_level,
                            "recorded_at": recorded_at,
                        });

                        let mut redis = state.redis.clone();
                        let _: Result<i64, _> = redis::cmd("PUBLISH")
                            .arg(format!("beacon:{beacon_token}"))
                            .arg(payload.to_string())
                            .query_async(&mut redis)
                            .await;

                        next_index += 1;

                        let _ = sender.send(Message::Text(
                            json!({
                                "type": "ack",
                                "point_index": next_index - 1,
                                "recorded_at": recorded_at
                            }).to_string().into()
                        )).await;
                    }
                    Ok(Message::Close(_)) => break,
                    Ok(Message::Ping(bytes)) => {
                        let _ = sender.send(Message::Pong(bytes)).await;
                    }
                    Err(_) => break,
                    _ => {}
                }
            }
        }
    }

    Ok(())
}
