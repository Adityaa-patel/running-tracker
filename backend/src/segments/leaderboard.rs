use redis::aio::ConnectionManager;
use uuid::Uuid;

use crate::error::AppError;

#[derive(Debug, Clone, Copy)]
pub struct LeaderboardChange {
    pub is_kom: bool,
}

/// Sorted sets only accept one score per user, so a slower repeat effort must not
/// overwrite a personal best. `ZADD LT CH` keeps the lowest score per member.
pub async fn record_effort(
    redis: &ConnectionManager,
    segment_id: Uuid,
    user_id: Uuid,
    elapsed_seconds: f64,
) -> Result<LeaderboardChange, AppError> {
    let key = format!("segment:{segment_id}:leaderboard:all");
    let mut connection = redis.clone();

    let _: i64 = redis::cmd("ZADD")
        .arg(&key)
        .arg("LT")
        .arg("CH")
        .arg(elapsed_seconds)
        .arg(user_id.to_string())
        .query_async(&mut connection)
        .await?;

    let rank: Option<i64> = redis::cmd("ZRANK")
        .arg(&key)
        .arg(user_id.to_string())
        .query_async(&mut connection)
        .await?;

    Ok(LeaderboardChange {
        is_kom: rank == Some(0),
    })
}

pub async fn best_time(
    redis: &ConnectionManager,
    segment_id: Uuid,
) -> Result<Option<(Uuid, f64)>, AppError> {
    let key = format!("segment:{segment_id}:leaderboard:all");
    let mut connection = redis.clone();
    let result: Vec<String> = redis::cmd("ZRANGE")
        .arg(&key)
        .arg(0)
        .arg(0)
        .arg("WITHSCORES")
        .query_async(&mut connection)
        .await?;

    if result.len() < 2 {
        return Ok(None);
    }

    let user_id = Uuid::parse_str(&result[0]).map_err(|_| AppError::Internal("bad redis member".into()))?;
    let score = result[1]
        .parse::<f64>()
        .map_err(|_| AppError::Internal("bad redis score".into()))?;
    Ok(Some((user_id, score)))
}

pub async fn rebuild(
    redis: &ConnectionManager,
    db: &sqlx::PgPool,
    segment_id: Uuid,
) -> Result<(), AppError> {
    let rows: Vec<(Uuid, f64)> = sqlx::query_as(
        r#"
        SELECT user_id, MIN(elapsed_seconds)
        FROM segment_efforts
        WHERE segment_id = $1
        GROUP BY user_id
        "#,
    )
    .bind(segment_id)
    .fetch_all(db)
    .await?;

    let key = format!("segment:{segment_id}:leaderboard:all");
    let mut connection = redis.clone();
    let _: i64 = redis::cmd("DEL").arg(&key).query_async(&mut connection).await?;

    for (user_id, elapsed) in rows {
        let _: i64 = redis::cmd("ZADD")
            .arg(&key)
            .arg(elapsed)
            .arg(user_id.to_string())
            .query_async(&mut connection)
            .await?;
    }

    Ok(())
}
