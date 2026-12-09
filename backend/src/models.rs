use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub display_name: String,
    pub bio: Option<String>,
    pub avatar_url: Option<String>,
    pub city: Option<String>,
    pub country: Option<String>,
    pub weight_kg: Option<f64>,
    pub ftp_watts: Option<i32>,
    pub max_hr: Option<i32>,
    pub resting_hr: Option<i32>,
    pub privacy_default: String,
    pub privacy_zone_lat: Option<f64>,
    pub privacy_zone_lng: Option<f64>,
    pub privacy_zone_radius_m: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct AthleteSummary {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub city: Option<String>,
    pub country: Option<String>,
}

impl User {
    pub const SELECT: &'static str = r#"
        SELECT
            u.id, u.username, u.email, u.display_name, u.bio, u.avatar_url,
            u.city, u.country, u.weight_kg::float8 AS weight_kg,
            u.ftp_watts, u.max_hr, u.resting_hr, u.privacy_default,
            ST_Y(u.privacy_zone_center::geometry) AS privacy_zone_lat,
            ST_X(u.privacy_zone_center::geometry) AS privacy_zone_lng,
            u.privacy_zone_radius_m, u.created_at
        FROM users u
    "#;
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Gear {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub brand: Option<String>,
    pub model: Option<String>,
    pub gear_type: String,
    pub max_distance_m: Option<f64>,
    pub total_distance_m: f64,
    pub is_default: bool,
    pub retired: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct FeedItem {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub sport_type: String,
    pub visibility: String,
    pub start_time: DateTime<Utc>,
    pub elapsed_seconds: i32,
    pub moving_seconds: i32,
    pub distance_meters: f64,
    pub elevation_gain_meters: f64,
    pub avg_speed_mps: f64,
    pub relative_effort: Option<i32>,
    pub encoded_polyline: Option<String>,
    pub kudos_count: i64,
    pub comment_count: i64,
    pub has_kudos: bool,
    pub athlete_username: String,
    pub athlete_display_name: String,
    pub athlete_avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ActivitySummary {
    pub id: Uuid,
    pub user_id: Uuid,
    pub gear_id: Option<Uuid>,
    pub title: String,
    pub description: Option<String>,
    pub sport_type: String,
    pub visibility: String,
    pub start_time: DateTime<Utc>,
    pub timezone: String,
    pub elapsed_seconds: i32,
    pub moving_seconds: i32,
    pub distance_meters: f64,
    pub elevation_gain_meters: f64,
    pub elevation_loss_meters: f64,
    pub avg_speed_mps: f64,
    pub max_speed_mps: f64,
    pub avg_hr: Option<i32>,
    pub max_hr: Option<i32>,
    pub avg_cadence: Option<i32>,
    pub avg_watts: Option<i32>,
    pub normalized_power: Option<i32>,
    pub calories: Option<i32>,
    pub relative_effort: Option<i32>,
    pub encoded_polyline: Option<String>,
    pub splits_json: Value,
    pub created_at: DateTime<Utc>,
    pub athlete_username: String,
    pub athlete_display_name: String,
    pub athlete_avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct StreamPoint {
    pub point_index: i32,
    pub recorded_at: DateTime<Utc>,
    pub elapsed_sec: f64,
    pub lat: f64,
    pub lng: f64,
    pub elevation_m: Option<f64>,
    pub speed_mps: Option<f64>,
    pub grade_percent: Option<f64>,
    pub heart_rate: Option<i32>,
    pub cadence: Option<i32>,
    pub watts: Option<i32>,
    pub temperature_c: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct ActivityDetail {
    pub activity: ActivitySummary,
    pub streams: Vec<StreamPoint>,
    pub efforts: Vec<EffortView>,
    pub photos: Vec<Photo>,
    pub kudos_count: i64,
    pub comment_count: i64,
    pub has_kudos: bool,
    pub is_owner: bool,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Photo {
    pub id: Uuid,
    pub activity_id: Uuid,
    pub url: String,
    pub caption: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Goal {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub metric: String,
    pub period: String,
    pub sport_type: Option<String>,
    pub target_value: f64,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub current_value: f64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Notification {
    pub id: Uuid,
    pub user_id: Uuid,
    pub kind: String,
    pub payload: Value,
    pub read_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct BestEffortRecord {
    pub distance_meters: f64,
    pub elapsed_seconds: f64,
    pub achieved_at: DateTime<Utc>,
    pub activity_id: Uuid,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct CalendarActivity {
    pub id: Uuid,
    pub title: String,
    pub sport_type: String,
    pub visibility: String,
    pub start_time: DateTime<Utc>,
    pub distance_meters: f64,
    pub moving_seconds: i32,
    pub elevation_gain_meters: f64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Segment {
    pub id: Uuid,
    pub creator_id: Uuid,
    pub name: String,
    pub sport_type: String,
    pub distance_meters: f64,
    pub elevation_gain_meters: f64,
    pub avg_grade_percent: f64,
    pub climb_category: i32,
    pub is_hazardous: bool,
    pub geojson: String,
    pub start_lat: f64,
    pub start_lng: f64,
    pub end_lat: f64,
    pub end_lng: f64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct EffortView {
    pub id: Uuid,
    pub segment_id: Uuid,
    pub segment_name: String,
    pub elapsed_seconds: f64,
    pub avg_speed_mps: f64,
    pub avg_watts: Option<i32>,
    pub avg_hr: Option<i32>,
    pub pr_rank: Option<i32>,
    pub is_kom: bool,
    pub achieved_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct LeaderboardEntry {
    pub rank: i64,
    pub user_id: Uuid,
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub elapsed_seconds: f64,
    pub achieved_at: DateTime<Utc>,
    pub is_kom: bool,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Club {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub sport_type: Option<String>,
    pub city: Option<String>,
    pub cover_url: Option<String>,
    pub is_private: bool,
    pub member_count: i64,
    pub is_member: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ClubLeaderboardEntry {
    pub rank: i64,
    pub user_id: Uuid,
    pub username: String,
    pub display_name: String,
    pub distance_meters: f64,
    pub elevation_gain_meters: f64,
    pub moving_seconds: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Challenge {
    pub id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub sport_type: Option<String>,
    pub metric: String,
    pub target_value: f64,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub badge_url: Option<String>,
    pub participant_count: i64,
    pub joined: bool,
    pub current_value: Option<f64>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct TrainingWeek {
    pub week_start: NaiveDate,
    pub distance_meters: f64,
    pub elevation_gain_meters: f64,
    pub moving_seconds: i64,
    pub active_days: i64,
    pub sports: Value,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct AthleteStats {
    pub activity_count: i64,
    pub distance_meters: f64,
    pub elevation_gain_meters: f64,
    pub moving_seconds: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct FollowCounts {
    pub followers: i64,
    pub following: i64,
    pub is_following: bool,
    pub follows_you: bool,
}

#[derive(Debug, Serialize)]
pub struct ProfileResponse {
    pub user: User,
    pub stats: AthleteStats,
    pub follow: FollowCounts,
    pub gear: Vec<Gear>,
    pub training_log: Vec<TrainingWeek>,
    pub records: Vec<BestEffortRecord>,
    pub recent: Vec<FeedItem>,
}
