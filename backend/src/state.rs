use std::sync::Arc;

use redis::{aio::ConnectionManager, Client};
use sqlx::PgPool;
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::{config::Config, storage::Storage};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub redis: ConnectionManager,
    pub redis_client: Client,
    pub storage: Storage,
    pub config: Arc<Config>,
    pub matcher_tx: mpsc::Sender<Uuid>,
}
