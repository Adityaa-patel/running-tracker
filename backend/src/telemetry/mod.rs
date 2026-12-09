pub mod export;
pub mod efforts;
pub mod kalman;
pub mod parser;
pub mod pipeline;
pub mod privacy;
pub mod smoothing;
pub mod splits;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use pipeline::{process, PipelineOutput, ProcessedPoint};
pub use efforts::BestEffort;
pub use splits::Split;

#[derive(Debug, Clone, Default)]
pub struct RawPoint {
    pub lat: f64,
    pub lng: f64,
    pub elevation: Option<f64>,
    pub time: Option<DateTime<Utc>>,
    pub heart_rate: Option<i32>,
    pub cadence: Option<i32>,
    pub watts: Option<i32>,
    pub temperature_c: Option<f64>,
    pub device_speed_mps: Option<f64>,
    pub accuracy_m: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacyZone {
    pub lat: f64,
    pub lng: f64,
    pub radius_m: f64,
}

#[derive(Debug, Error)]
pub enum TelemetryError {
    #[error("could not parse telemetry file: {0}")]
    Parse(String),
    #[error("the file did not contain enough GPS points")]
    NotEnoughPoints,
    #[error("the file contains invalid coordinates")]
    InvalidCoordinates,
}
