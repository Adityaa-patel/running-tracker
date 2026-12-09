pub mod activities;
pub mod athletes;
pub mod auth;
pub mod beacon;
pub mod calendar;
pub mod challenges;
pub mod clubs;
pub mod common;
pub mod feed;
pub mod gear;
pub mod goals;
pub mod heatmap;
pub mod notifications;
pub mod photos;
pub mod segments;
pub mod ws;

use axum::{
    routing::{delete, get, patch, post},
    Json, Router,
};
use serde_json::{json, Value};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/healthz", get(health))
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/athletes/me", patch(athletes::update_me))
        .route("/athletes/me/privacy", patch(athletes::update_privacy))
        .route("/athletes/me/calendar", get(calendar::month))
        .route("/athletes", get(athletes::search))
        .route("/athletes/:username/followers", get(athletes::followers))
        .route("/athletes/:username/following", get(athletes::following))
        .route("/athletes/:username", get(athletes::profile))
        .route("/athletes/:id/follow", post(athletes::follow))
        .route("/athletes/:id/follow", delete(athletes::unfollow))
        .route(
            "/athletes/me/follow-requests/:id/accept",
            post(athletes::accept_follow_request),
        )
        .route(
            "/athletes/me/follow-requests/:id/decline",
            post(athletes::decline_follow_request),
        )
        .route("/gear", get(gear::list))
        .route("/gear", post(gear::create))
        .route("/gear/:id/retire", patch(gear::retire))
        .route("/activities/upload", post(activities::upload))
        .route("/activities/manual", post(activities::manual))
        .route("/activities/live/start", post(activities::live_start))
        .route("/activities/live/:id/stream", get(ws::live::activity_socket))
        .route("/activities/live/:id/finish", post(activities::live_finish))
        .route("/activities/:id", get(activities::detail))
        .route("/activities/:id", patch(activities::update))
        .route("/activities/:id", delete(activities::delete_activity))
        .route("/activities/:id/export.gpx", get(activities::export_gpx))
        .route("/feed", get(feed::list))
        .route("/activities/:id/kudos", post(feed::add_kudos))
        .route("/activities/:id/kudos", delete(feed::remove_kudos))
        .route("/activities/:id/comments", get(feed::comments))
        .route("/activities/:id/comments", post(feed::add_comment))
        .route("/activities/:id/photos", post(photos::upload))
        .route("/photos/:id", delete(photos::delete))
        .route("/segments/explore", get(segments::explore))
        .route("/segments", post(segments::create))
        .route("/segments/:id", get(segments::detail))
        .route("/segments/:id/leaderboard", get(segments::leaderboard))
        .route("/clubs", get(clubs::list))
        .route("/clubs", post(clubs::create))
        .route("/clubs/:id/join", post(clubs::join))
        .route("/clubs/:id/leaderboard", get(clubs::leaderboard))
        .route("/challenges", get(challenges::list))
        .route("/challenges/:id/join", post(challenges::join))
        .route("/goals", get(goals::list))
        .route("/goals", post(goals::create))
        .route("/goals/:id", patch(goals::toggle))
        .route("/goals/:id", delete(goals::delete))
        .route("/beacon/:token", get(beacon::view))
        .route("/beacon/:token/subscribe", get(ws::beacon::subscribe))
        .route("/heatmap/:z/:x/:y", get(heatmap::tile))
        .route("/notifications", get(notifications::list))
        .route("/notifications/read", post(notifications::mark_read))
}

pub async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}
