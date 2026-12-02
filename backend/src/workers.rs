use uuid::Uuid;

use crate::{segments::matcher, state::AppState};

pub async fn segment_worker(state: AppState, mut receiver: tokio::sync::mpsc::Receiver<Uuid>) {
    while let Some(activity_id) = receiver.recv().await {
        match matcher::match_activity(&state, activity_id).await {
            Ok(matched) => {
                tracing::info!(%activity_id, matched, "segment matching finished");
                invalidate_heatmap(&state).await;
            }
            Err(err) => {
                tracing::error!(%activity_id, %err, "segment matching failed");
            }
        }
    }
}

async fn invalidate_heatmap(state: &AppState) {
    let mut connection = state.redis.clone();
    let result: Result<i64, _> = redis::cmd("PUBLISH")
        .arg("heatmap:invalidate")
        .arg("activity-ingested")
        .query_async(&mut connection)
        .await;

    if let Err(err) = result {
        tracing::warn!(%err, "could not publish heatmap invalidation");
    }
}
