use std::time::Duration;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;

use crate::{error::AppError, state::AppState};

pub async fn subscribe(
    State(state): State<AppState>,
    Path(token): Path<String>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, AppError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM live_sessions WHERE beacon_token = $1)",
    )
    .bind(&token)
    .fetch_one(&state.db)
    .await?;

    if !exists {
        return Err(AppError::NotFound);
    }

    let socket_state = state.clone();
    Ok(upgrade.on_upgrade(move |socket| async move {
        let _ = relay(socket, socket_state, token).await;
    }))
}

async fn relay(socket: WebSocket, state: AppState, token: String) -> Result<(), AppError> {
    let (mut sender, mut receiver) = socket.split();
    let mut pubsub = state.redis_client.get_async_pubsub().await?;
    pubsub.subscribe(format!("beacon:{token}")).await?;

    let mut messages = pubsub.on_message();
    let mut ticker = tokio::time::interval(Duration::from_secs(25));

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                if sender.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
            payload = messages.next() => {
                let Some(message) = payload else { break; };
                let payload: String = message.get_payload()?;
                let finished = payload.contains("\"finished\"");
                if sender.send(Message::Text(payload.into())).await.is_err() {
                    break;
                }
                if finished {
                    let _ = sender.send(Message::Text(
                        json!({ "type": "closed" }).to_string().into()
                    )).await;
                    break;
                }
            }
            client = receiver.next() => {
                match client {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(Message::Ping(bytes))) => {
                        let _ = sender.send(Message::Pong(bytes)).await;
                    }
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }

    Ok(())
}
