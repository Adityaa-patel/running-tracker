use std::path::PathBuf;

use anyhow::{Context, Result};
use chrono::{DateTime, Duration, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use veloce::{
    auth::password,
    segments::leaderboard,
    telemetry::{
        parser, process, smoothing, PipelineOutput, PrivacyZone, ProcessedPoint, RawPoint,
    },
};

struct DemoUser {
    username: &'static str,
    email: &'static str,
    display_name: &'static str,
    bio: &'static str,
    city: &'static str,
    country: &'static str,
    weight_kg: f64,
    ftp_watts: i32,
    max_hr: i32,
    resting_hr: i32,
}

const USERS: &[DemoUser] = &[
    DemoUser {
        username: "lena",
        email: "lena@veloce.local",
        display_name: "Lena Voss",
        bio: "Trail runner. Lives for the last 200 metres of a climb.",
        city: "Chamonix",
        country: "FR",
        weight_kg: 58.0,
        ftp_watts: 244,
        max_hr: 192,
        resting_hr: 48,
    },
    DemoUser {
        username: "marc",
        email: "marc@veloce.local",
        display_name: "Marc Alder",
        bio: "Road and gravel, mostly for the bakeries at the end.",
        city: "Sausalito",
        country: "US",
        weight_kg: 76.0,
        ftp_watts: 315,
        max_hr: 188,
        resting_hr: 51,
    },
    DemoUser {
        username: "ines",
        email: "ines@veloce.local",
        display_name: "Ines Roux",
        bio: "Skyline laps before work.",
        city: "Chamonix",
        country: "FR",
        weight_kg: 61.0,
        ftp_watts: 210,
        max_hr: 196,
        resting_hr: 52,
    },
    DemoUser {
        username: "tom",
        email: "tom@veloce.local",
        display_name: "Tom Ibarra",
        bio: "Coastal miles, cold water, strong coffee.",
        city: "Mill Valley",
        country: "US",
        weight_kg: 79.0,
        ftp_watts: 338,
        max_hr: 185,
        resting_hr: 49,
    },
];

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "postgres://veloce:veloce@localhost:5432/veloce".into());
    let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".into());

    let pool = PgPool::connect(&database_url)
        .await
        .context("connect to postgres")?;

    let password_hash = password::hash_password("veloce-demo")?;
    let mut ids = Vec::new();

    for user in USERS {
        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO users (
                username, email, password_hash, display_name, bio, city, country,
                weight_kg, ftp_watts, max_hr, resting_hr, privacy_default,
                privacy_zone_center, privacy_zone_radius_m
            ) VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'public',
                ST_SetSRID(ST_MakePoint($13, $12), 4326)::geography, 250
            )
            ON CONFLICT (username) DO UPDATE SET
                password_hash = EXCLUDED.password_hash,
                display_name = EXCLUDED.display_name,
                bio = EXCLUDED.bio,
                city = EXCLUDED.city,
                country = EXCLUDED.country,
                weight_kg = EXCLUDED.weight_kg,
                ftp_watts = EXCLUDED.ftp_watts,
                max_hr = EXCLUDED.max_hr,
                resting_hr = EXCLUDED.resting_hr
            RETURNING id
            "#,
        )
        .bind(user.username)
        .bind(user.email)
        .bind(&password_hash)
        .bind(user.display_name)
        .bind(user.bio)
        .bind(user.city)
        .bind(user.country)
        .bind(user.weight_kg)
        .bind(user.ftp_watts)
        .bind(user.max_hr)
        .bind(user.resting_hr)
        .bind(if user.city == "Chamonix" { 45.9237 } else { 37.8591 })
        .bind(if user.city == "Chamonix" { 6.8694 } else { -122.4853 })
        .fetch_one(&pool)
        .await
        .with_context(|| format!("upsert user {}", user.username))?;
        ids.push(id);
    }

    reset_demo_data(&pool, &ids).await?;

    let lena = ids[0];
    let marc = ids[1];
    let ines = ids[2];
    let tom = ids[3];

    let lena_shoes = gear(
        &pool,
        lena,
        "Terra Kiger 9",
        "Hoka",
        "shoes",
        Some(800_000.0),
        true,
    )
    .await?;
    let ines_shoes = gear(
        &pool,
        ines,
        "Speedgoat 6",
        "Hoka",
        "shoes",
        Some(750_000.0),
        true,
    )
    .await?;
    let marc_bike = gear(&pool, marc, "Domane SL 7", "Trek", "bike", None, true).await?;
    let tom_bike = gear(
        &pool,
        tom,
        "Stigmata CC",
        "Santa Cruz",
        "bike",
        None,
        true,
    )
    .await?;

    let chamonix = read_track("chamonix-ridge.gpx")?;
    let marin = read_track("marin-headlands.gpx")?;

    let lena_activity = insert_activity(
        &pool,
        lena,
        Some(lena_shoes),
        "Col des Montets ridge line",
        "trail_run",
        "public",
        &chamonix,
        None,
        Duration::hours(0),
    )
    .await?;
    let ines_activity = insert_activity(
        &pool,
        ines,
        Some(ines_shoes),
        "Foggy repeats above Argentière",
        "trail_run",
        "followers",
        &chamonix,
        None,
        Duration::days(1),
    )
    .await?;
    let marc_activity = insert_activity(
        &pool,
        marc,
        Some(marc_bike),
        "Headlands before the wind",
        "ride",
        "public",
        &marin,
        None,
        Duration::hours(3),
    )
    .await?;
    let tom_activity = insert_activity(
        &pool,
        tom,
        Some(tom_bike),
        "Muir Beach to Rodeo",
        "ride",
        "public",
        &marin,
        None,
        Duration::days(2),
    )
    .await?;

    let lena_segment = create_segment(
        &pool,
        lena_activity.0,
        lena,
        "Montets upper switchbacks",
        "trail_run",
        &lena_activity.1.points,
        0.10,
        0.46,
    )
    .await?;
    let ines_segment = create_segment(
        &pool,
        ines_activity.0,
        ines,
        "Argentière descent",
        "trail_run",
        &ines_activity.1.points,
        0.58,
        0.91,
    )
    .await?;
    let marc_segment = create_segment(
        &pool,
        marc_activity.0,
        marc,
        "Muir Beach climb",
        "ride",
        &marc_activity.1.points,
        0.18,
        0.50,
    )
    .await?;
    let tom_segment = create_segment(
        &pool,
        tom_activity.0,
        tom,
        "Rodeo Valley drag",
        "ride",
        &tom_activity.1.points,
        0.47,
        0.83,
    )
    .await?;

    let segments = vec![
        (lena_segment, "trail_run"),
        (ines_segment, "trail_run"),
        (marc_segment, "ride"),
        (tom_segment, "ride"),
    ];

    for (segment_id, sport) in segments.iter() {
        let activity_ids = match *sport {
            "trail_run" => vec![(lena, lena_activity.0), (ines, ines_activity.0)],
            _ => vec![(marc, marc_activity.0), (tom, tom_activity.0)],
        };
        for (user_id, activity_id) in activity_ids {
            let factor = if user_id == lena || user_id == marc {
                0.94
            } else {
                1.08
            };
            seed_effort(&pool, *segment_id, user_id, activity_id, factor, *sport).await?;
        }
    }

    sqlx::query(
        r#"
        WITH ranked AS (
            SELECT id, ROW_NUMBER() OVER (
                PARTITION BY segment_id, user_id ORDER BY elapsed_seconds ASC
            ) AS rank
            FROM segment_efforts
        )
        UPDATE segment_efforts e
        SET pr_rank = CASE WHEN r.rank <= 3 THEN r.rank::int ELSE NULL END
        FROM ranked r
        WHERE e.id = r.id
        "#,
    )
    .execute(&pool)
    .await?;

    sqlx::query("UPDATE segment_efforts SET is_kom = FALSE")
        .execute(&pool)
        .await?;
    sqlx::query(
        r#"
        WITH best AS (
            SELECT DISTINCT ON (segment_id) id
            FROM segment_efforts
            ORDER BY segment_id, elapsed_seconds ASC
        )
        UPDATE segment_efforts e SET is_kom = TRUE
        FROM best WHERE e.id = best.id
        "#,
    )
    .execute(&pool)
    .await?;

    seed_social(
        &pool,
        &ids,
        &[
            lena_activity.0,
            ines_activity.0,
            marc_activity.0,
            tom_activity.0,
        ],
    )
    .await?;
    seed_clubs_and_challenges(&pool, &ids).await?;
    refresh_challenge_progress(&pool, &ids).await?;

    if let Ok(client) = redis::Client::open(redis_url) {
        if let Ok(mut redis) = client.get_connection_manager().await {
            for (segment_id, _) in segments.iter() {
                let _ = leaderboard::rebuild(&redis, &pool, *segment_id).await;
            }
            let _: Result<i64, _> = redis::cmd("PUBLISH")
                .arg("heatmap:invalidate")
                .arg("seed")
                .query_async(&mut redis)
                .await;
        }
    }

    println!("Seeded Veloce.");
    println!("  lena / veloce-demo");
    println!("  marc / veloce-demo");
    println!("  ines / veloce-demo");
    println!("  tom  / veloce-demo");
    Ok(())
}

async fn reset_demo_data(pool: &PgPool, ids: &[Uuid]) -> Result<()> {
    sqlx::query("DELETE FROM segments WHERE creator_id = ANY($1)")
        .bind(ids)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM activities WHERE user_id = ANY($1)")
        .bind(ids)
        .execute(pool)
        .await?;
    sqlx::query("UPDATE gear SET total_distance_m = 0 WHERE user_id = ANY($1)")
        .bind(ids)
        .execute(pool)
        .await?;
    Ok(())
}

async fn gear(
    pool: &PgPool,
    user_id: Uuid,
    name: &str,
    brand: &str,
    gear_type: &str,
    max_distance_m: Option<f64>,
    is_default: bool,
) -> Result<Uuid> {
    let existing: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM gear WHERE user_id = $1 AND name = $2 AND gear_type = $3 LIMIT 1",
    )
    .bind(user_id)
    .bind(name)
    .bind(gear_type)
    .fetch_optional(pool)
    .await?;

    if let Some(id) = existing {
        if is_default {
            sqlx::query(
                "UPDATE gear SET is_default = FALSE WHERE user_id = $1 AND gear_type = $2 AND id <> $3",
            )
            .bind(user_id)
            .bind(gear_type)
            .bind(id)
            .execute(pool)
            .await?;
        }
        sqlx::query("UPDATE gear SET retired = FALSE, is_default = $2 WHERE id = $1")
            .bind(id)
            .bind(is_default)
            .execute(pool)
            .await?;
        return Ok(id);
    }

    if is_default {
        sqlx::query(
            "UPDATE gear SET is_default = FALSE WHERE user_id = $1 AND gear_type = $2",
        )
        .bind(user_id)
        .bind(gear_type)
        .execute(pool)
        .await?;
    }

    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO gear (user_id, name, brand, gear_type, max_distance_m, is_default)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(name)
    .bind(brand)
    .bind(gear_type)
    .bind(max_distance_m)
    .bind(is_default)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

fn read_track(name: &str) -> Result<Vec<RawPoint>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../infra/seed")
        .join(name);
    let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
    parser::parse_gpx(&bytes).map_err(|err| anyhow::anyhow!("parse {}: {err}", path.display()))
}

#[allow(clippy::too_many_arguments)]
async fn insert_activity(
    pool: &PgPool,
    user_id: Uuid,
    gear_id: Option<Uuid>,
    title: &str,
    sport_type: &str,
    visibility: &str,
    raw_points: &[RawPoint],
    zone: Option<&PrivacyZone>,
    offset: Duration,
) -> Result<(Uuid, PipelineOutput)> {
    let shifted: Vec<RawPoint> = raw_points
        .iter()
        .cloned()
        .map(|mut point| {
            if let Some(time) = point.time {
                point.time = Some(time + offset);
            }
            point
        })
        .collect();

    let weight = if sport_type == "ride" { 76.0 } else { 59.0 };
    let processed = process(shifted, sport_type, zone, weight, Some(190))
        .map_err(|err| anyhow::anyhow!("pipeline: {err}"))?;

    let activity_id = Uuid::new_v4();
    let splits = serde_json::to_value(&processed.splits)?;

    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"
        INSERT INTO activities (
            id, user_id, gear_id, title, description, sport_type, visibility,
            start_time, timezone, elapsed_seconds, moving_seconds, distance_meters,
            elevation_gain_meters, elevation_loss_meters, avg_speed_mps, max_speed_mps,
            avg_hr, max_hr, avg_cadence, avg_watts, normalized_power, calories,
            relative_effort, route_geom, public_route_geom, encoded_polyline,
            splits_json
        ) VALUES (
            $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,
            $17,$18,$19,$20,$21,$22,$23,
            ST_GeomFromText($24, 4326),
            ST_GeomFromText($25, 4326),
            $26,$27
        )
        "#,
    )
    .bind(activity_id)
    .bind(user_id)
    .bind(gear_id)
    .bind(title)
    .bind(description_for(sport_type))
    .bind(sport_type)
    .bind(visibility)
    .bind(processed.start_time)
    .bind(if sport_type == "ride" {
        "America/Los_Angeles"
    } else {
        "Europe/Paris"
    })
    .bind(processed.elapsed_seconds)
    .bind(processed.moving_seconds)
    .bind(processed.distance_meters)
    .bind(processed.elevation_gain_meters)
    .bind(processed.elevation_loss_meters)
    .bind(processed.avg_speed_mps)
    .bind(processed.max_speed_mps)
    .bind(processed.avg_hr)
    .bind(processed.max_hr)
    .bind(processed.avg_cadence)
    .bind(processed.avg_watts)
    .bind(processed.normalized_power)
    .bind(processed.calories)
    .bind(processed.relative_effort)
    .bind(processed.route_wkt.as_deref())
    .bind(processed.public_route_wkt.as_deref())
    .bind(processed.encoded_polyline.as_deref())
    .bind(&splits)
    .execute(&mut *tx)
    .await?;

    insert_streams(&mut tx, activity_id, &processed).await?;

    if let Some(gear_id) = gear_id {
        sqlx::query("UPDATE gear SET total_distance_m = total_distance_m + $1 WHERE id = $2")
            .bind(processed.distance_meters)
            .bind(gear_id)
            .execute(&mut *tx)
            .await?;
    }

    for effort in &processed.best_efforts {
        sqlx::query(
            r#"
            INSERT INTO activity_best_efforts (
                activity_id, user_id, distance_meters, elapsed_seconds, achieved_at
            ) VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (activity_id, distance_meters) DO NOTHING
            "#,
        )
        .bind(activity_id)
        .bind(user_id)
        .bind(effort.distance_meters)
        .bind(effort.elapsed_seconds)
        .bind(processed.start_time)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok((activity_id, processed))
}

fn description_for(sport_type: &str) -> Option<&'static str> {
    match sport_type {
        "ride" => Some("Rolling out before the wind picked up. Two short climbs, one long descent."),
        "trail_run" => Some("Ridge line was clear until the last kilometre. Legs felt good on the upper switchbacks."),
        _ => None,
    }
}

async fn insert_streams(
    tx: &mut Transaction<'_, Postgres>,
    activity_id: Uuid,
    processed: &PipelineOutput,
) -> Result<()> {
    let count = processed.points.len();
    let mut point_index = Vec::with_capacity(count);
    let mut recorded_at = Vec::with_capacity(count);
    let mut elapsed = Vec::with_capacity(count);
    let mut lng = Vec::with_capacity(count);
    let mut lat = Vec::with_capacity(count);
    let mut elevation = Vec::with_capacity(count);
    let mut speed = Vec::with_capacity(count);
    let mut grade = Vec::with_capacity(count);
    let mut heart_rate = Vec::with_capacity(count);
    let mut cadence = Vec::with_capacity(count);
    let mut watts = Vec::with_capacity(count);
    let mut temperature = Vec::with_capacity(count);

    for point in &processed.points {
        point_index.push(point.point_index);
        recorded_at.push(point.recorded_at.unwrap_or(processed.start_time));
        elapsed.push(point.elapsed_sec);
        lng.push(point.lng);
        lat.push(point.lat);
        elevation.push(point.elevation);
        speed.push(point.speed_mps);
        grade.push(point.grade_percent);
        heart_rate.push(point.heart_rate);
        cadence.push(point.cadence);
        watts.push(point.watts);
        temperature.push(point.temperature_c);
    }

    sqlx::query(
        r#"
        INSERT INTO activity_streams (
            activity_id, point_index, recorded_at, elapsed_sec, location,
            elevation_m, speed_mps, grade_percent, heart_rate, cadence, watts,
            temperature_c
        )
        SELECT
            $1, s.point_index, s.recorded_at, s.elapsed_sec,
            ST_SetSRID(ST_MakePoint(s.lng, s.lat), 4326)::geography,
            s.elevation, s.speed, s.grade, s.hr, s.cadence, s.watts, s.temp
        FROM UNNEST(
            $2::int[], $3::timestamptz[], $4::float8[], $5::float8[], $6::float8[],
            $7::float8[], $8::float8[], $9::float8[], $10::int[], $11::int[],
            $12::int[], $13::float8[]
        ) AS s(
            point_index, recorded_at, elapsed_sec, lng, lat, elevation, speed,
            grade, hr, cadence, watts, temp
        )
        "#,
    )
    .bind(activity_id)
    .bind(point_index)
    .bind(recorded_at)
    .bind(elapsed)
    .bind(lng)
    .bind(lat)
    .bind(elevation)
    .bind(speed)
    .bind(grade)
    .bind(heart_rate)
    .bind(cadence)
    .bind(watts)
    .bind(temperature)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn create_segment(
    pool: &PgPool,
    activity_id: Uuid,
    creator_id: Uuid,
    name: &str,
    sport_type: &str,
    processed: &[ProcessedPoint],
    f_start: f64,
    f_end: f64,
) -> Result<Uuid> {
    let last = (processed.len() - 1) as f64;
    let start_index = (f_start * last).round() as usize;
    let end_index = (f_end * last).round() as usize;
    let elevations: Vec<f64> = processed[start_index..=end_index]
        .iter()
        .map(|point| point.elevation.unwrap_or(0.0))
        .collect();
    let (gain, _) = smoothing::elevation_gain_loss(&elevations, 1.5);

    let length_m: f64 = sqlx::query_scalar(
        r#"
        SELECT ST_Length(ST_LineSubstring(route_geom, $2, $3)::geography)
        FROM activities WHERE id = $1
        "#,
    )
    .bind(activity_id)
    .bind(f_start)
    .bind(f_end)
    .fetch_one(pool)
    .await?;

    let avg_grade = if length_m > 0.0 {
        gain / length_m * 100.0
    } else {
        0.0
    };
    let category = smoothing::climb_category(length_m, avg_grade);

    let id: Uuid = sqlx::query_scalar(
        r#"
        WITH line AS (
            SELECT ST_Force2D(ST_LineSubstring(route_geom, $2, $3)) AS geom
            FROM activities WHERE id = $1
        )
        INSERT INTO segments (
            creator_id, name, sport_type, distance_meters, elevation_gain_meters,
            avg_grade_percent, climb_category, segment_geom, start_point, end_point
        )
        SELECT $4, $5, $6, $7, $8, $9, $10, geom,
               ST_StartPoint(geom)::geography,
               ST_EndPoint(geom)::geography
        FROM line
        RETURNING id
        "#,
    )
    .bind(activity_id)
    .bind(f_start)
    .bind(f_end)
    .bind(creator_id)
    .bind(name)
    .bind(sport_type)
    .bind(length_m)
    .bind(gain)
    .bind(avg_grade)
    .bind(category)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

async fn seed_effort(
    pool: &PgPool,
    segment_id: Uuid,
    user_id: Uuid,
    activity_id: Uuid,
    factor: f64,
    sport_type: &str,
) -> Result<()> {
    let (distance, start_index, _end_index): (f64, i32, i32) = sqlx::query_as(
        "SELECT distance_meters, 0, 1 FROM segments WHERE id = $1",
    )
    .bind(segment_id)
    .fetch_one(pool)
    .await?;

    let (best_speed, avg_hr, avg_watts): (f64, i32, i32) = if sport_type == "ride" {
        (9.2, 151, 238)
    } else {
        (3.4, 148, 214)
    };
    let elapsed = distance / best_speed * factor;

    let points: i64 =
        sqlx::query_scalar("SELECT count(*) FROM activity_streams WHERE activity_id = $1")
            .bind(activity_id)
            .fetch_one(pool)
            .await?;
    let end_index = (points - 1).max(1) as i32;

    let achieved_at: DateTime<Utc> = sqlx::query_scalar(
        "SELECT start_time + interval '12 minutes' FROM activities WHERE id = $1",
    )
    .bind(activity_id)
    .fetch_one(pool)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO segment_efforts (
            segment_id, activity_id, user_id, start_index, end_index,
            elapsed_seconds, avg_speed_mps, avg_watts, avg_hr, achieved_at
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        ON CONFLICT (segment_id, activity_id, start_index) DO NOTHING
        "#,
    )
    .bind(segment_id)
    .bind(activity_id)
    .bind(user_id)
    .bind(start_index)
    .bind(end_index)
    .bind(elapsed)
    .bind(distance / elapsed)
    .bind(avg_watts)
    .bind(avg_hr)
    .bind(achieved_at)
    .execute(pool)
    .await?;

    Ok(())
}

async fn seed_social(
    pool: &PgPool,
    ids: &[Uuid],
    activities: &[Uuid],
) -> Result<()> {
    for (index, activity_id) in activities.iter().enumerate() {
        for (offset, user_id) in ids.iter().enumerate() {
            if offset == index {
                continue;
            }
            if (offset + index) % 2 == 0 {
                sqlx::query(
                    "INSERT INTO kudos (activity_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
                )
                .bind(activity_id)
                .bind(user_id)
                .execute(pool)
                .await?;
            }
        }
    }

    let comments = [
        (activities[0], ids[2], "That upper traverse is brutal in the fog."),
        (activities[2], ids[3], "Wind turned around at Muir Beach, yeah?"),
    ];
    for (activity_id, user_id, body) in comments {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM comments WHERE activity_id = $1 AND user_id = $2 AND body = $3)",
        )
        .bind(activity_id)
        .bind(user_id)
        .bind(body)
        .fetch_one(pool)
        .await?;
        if !exists {
            sqlx::query("INSERT INTO comments (activity_id, user_id, body) VALUES ($1, $2, $3)")
                .bind(activity_id)
                .bind(user_id)
                .bind(body)
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}

async fn seed_clubs_and_challenges(pool: &PgPool, ids: &[Uuid]) -> Result<()> {
    let lena = ids[0];
    let marc = ids[1];
    let ines = ids[2];
    let tom = ids[3];

    for (follower, following) in [
        (lena, marc),
        (marc, lena),
        (ines, lena),
        (tom, marc),
        (lena, ines),
        (marc, tom),
    ] {
        sqlx::query(
            "INSERT INTO follows (follower_id, following_id, status) VALUES ($1, $2, 'accepted') ON CONFLICT DO NOTHING",
        )
        .bind(follower)
        .bind(following)
        .execute(pool)
        .await?;
    }

    let trail_club: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM clubs WHERE name = 'Mont Blanc Vertical' LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;

    let trail_club = match trail_club {
        Some(id) => id,
        None => {
            let id: Uuid = sqlx::query_scalar(
                r#"
                INSERT INTO clubs (owner_id, name, description, sport_type, city, is_private)
                VALUES ($1, 'Mont Blanc Vertical', 'Early starts, steep finishes.', 'trail_run', 'Chamonix', FALSE)
                RETURNING id
                "#,
            )
            .bind(lena)
            .fetch_one(pool)
            .await?;
            id
        }
    };

    let ride_club: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM clubs WHERE name = 'Headlands Cyclery' LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;
    let ride_club = match ride_club {
        Some(id) => id,
        None => {
            let id: Uuid = sqlx::query_scalar(
                r#"
                INSERT INTO clubs (owner_id, name, description, sport_type, city, is_private)
                VALUES ($1, 'Headlands Cyclery', 'Coastal laps and bakery stops.', 'ride', 'Sausalito', FALSE)
                RETURNING id
                "#,
            )
            .bind(marc)
            .fetch_one(pool)
            .await?;
            id
        }
    };

    for (club_id, user_id, role) in [
        (trail_club, ids[0], "admin"),
        (trail_club, ids[2], "member"),
        (ride_club, ids[1], "admin"),
        (ride_club, ids[3], "member"),
    ] {
        sqlx::query(
            "INSERT INTO club_members (club_id, user_id, role) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
        )
        .bind(club_id)
        .bind(user_id)
        .bind(role)
        .execute(pool)
        .await?;
    }

    let vert: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM challenges WHERE title = 'December Vert' LIMIT 1")
            .fetch_optional(pool)
            .await?;
    let vert = match vert {
        Some(id) => id,
        None => sqlx::query_scalar(
            r#"
            INSERT INTO challenges (title, description, metric, target_value, starts_at, ends_at)
            VALUES ('December Vert', 'Five thousand metres of climbing before the year turns.', 'elevation_gain_meters', 5000, '2026-12-01T00:00:00Z', '2026-12-31T23:59:59Z')
            RETURNING id
            "#,
        )
        .fetch_one(pool)
        .await?,
    };

    let distance: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM challenges WHERE title = '100 km on foot' LIMIT 1")
            .fetch_optional(pool)
            .await?;
    let distance = match distance {
        Some(id) => id,
        None => sqlx::query_scalar(
            r#"
            INSERT INTO challenges (title, description, metric, target_value, starts_at, ends_at)
            VALUES ('100 km on foot', 'Run or hike one hundred kilometres this month.', 'distance_meters', 100000, '2026-12-01T00:00:00Z', '2026-12-31T23:59:59Z')
            RETURNING id
            "#,
        )
        .fetch_one(pool)
        .await?,
    };

    for user_id in ids {
        for challenge_id in [vert, distance] {
            sqlx::query(
                "INSERT INTO challenge_participants (challenge_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            )
            .bind(challenge_id)
            .bind(user_id)
            .execute(pool)
            .await?;
        }
    }

    Ok(())
}

async fn refresh_challenge_progress(pool: &PgPool, ids: &[Uuid]) -> Result<()> {
    sqlx::query(
        r#"
        UPDATE challenge_participants cp
        SET
            current_value = coalesce((
                SELECT sum(CASE c.metric
                    WHEN 'distance_meters' THEN a.distance_meters
                    WHEN 'elevation_gain_meters' THEN a.elevation_gain_meters
                    WHEN 'moving_seconds' THEN a.moving_seconds
                    ELSE 0
                END)
                FROM activities a
                WHERE a.user_id = cp.user_id
                  AND (c.sport_type IS NULL OR c.sport_type = a.sport_type)
                  AND a.start_time BETWEEN c.starts_at AND c.ends_at
            ), 0),
            completed_at = NULL
        FROM challenges c
        WHERE cp.challenge_id = c.id
          AND cp.user_id = ANY($1)
        "#,
    )
    .bind(ids)
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        UPDATE challenge_participants cp
        SET completed_at = now()
        FROM challenges c
        WHERE cp.challenge_id = c.id
          AND cp.current_value >= c.target_value
          AND cp.completed_at IS NULL
        "#,
    )
    .execute(pool)
    .await?;

    Ok(())
}
