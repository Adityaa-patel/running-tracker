use chrono::{DateTime, Utc};
use serde::Serialize;

use super::{privacy, smoothing, splits::Split, PrivacyZone, RawPoint, TelemetryError};

#[derive(Debug, Clone, Default, Serialize)]
pub struct ProcessedPoint {
    pub point_index: i32,
    pub recorded_at: Option<DateTime<Utc>>,
    pub elapsed_sec: f64,
    pub distance_m: f64,
    pub lat: f64,
    pub lng: f64,
    pub elevation: Option<f64>,
    pub speed_mps: f64,
    pub grade_percent: f64,
    pub heart_rate: Option<i32>,
    pub cadence: Option<i32>,
    pub watts: Option<i32>,
    pub temperature_c: Option<f64>,
    pub accuracy_m: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PipelineOutput {
    pub points: Vec<ProcessedPoint>,
    pub start_time: DateTime<Utc>,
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
    pub route_wkt: Option<String>,
    pub public_route_wkt: Option<String>,
    pub encoded_polyline: Option<String>,
    pub splits: Vec<Split>,
    pub best_efforts: Vec<super::efforts::BestEffort>,
    pub public_start_index: Option<usize>,
    pub public_end_index: Option<usize>,
}

struct SportParams {
    max_speed_mps: f64,
    stationary_speed_mps: f64,
    max_acceleration_mps2: f64,
    met: f64,
}

fn sport_params(sport: &str) -> SportParams {
    match sport {
        "ride" | "gravel_ride" | "mtb" => SportParams {
            max_speed_mps: 32.0,
            stationary_speed_mps: 0.85,
            max_acceleration_mps2: 8.0,
            met: 8.0,
        },
        "trail_run" => SportParams {
            max_speed_mps: 12.0,
            stationary_speed_mps: 0.40,
            max_acceleration_mps2: 5.0,
            met: 11.0,
        },
        "run" => SportParams {
            max_speed_mps: 14.0,
            stationary_speed_mps: 0.45,
            max_acceleration_mps2: 5.5,
            met: 10.0,
        },
        "hike" => SportParams {
            max_speed_mps: 7.0,
            stationary_speed_mps: 0.35,
            max_acceleration_mps2: 3.5,
            met: 6.0,
        },
        "walk" => SportParams {
            max_speed_mps: 5.0,
            stationary_speed_mps: 0.30,
            max_acceleration_mps2: 3.0,
            met: 3.8,
        },
        "swim" => SportParams {
            max_speed_mps: 4.0,
            stationary_speed_mps: 0.25,
            max_acceleration_mps2: 2.5,
            met: 7.0,
        },
        _ => SportParams {
            max_speed_mps: 14.0,
            stationary_speed_mps: 0.45,
            max_acceleration_mps2: 5.5,
            met: 9.0,
        },
    }
}

pub fn process(
    raw: Vec<RawPoint>,
    sport: &str,
    zone: Option<&PrivacyZone>,
    weight_kg: f64,
    configured_max_hr: Option<i32>,
) -> Result<PipelineOutput, TelemetryError> {
    if raw.len() < 2 {
        return Err(TelemetryError::NotEnoughPoints);
    }

    let mut raw: Vec<RawPoint> = raw
        .into_iter()
        .filter(|point| {
            point.lat.is_finite()
                && point.lng.is_finite()
                && point.lat.abs() <= 90.0
                && point.lng.abs() <= 180.0
                && !(point.lat == 0.0 && point.lng == 0.0)
        })
        .collect();

    raw.sort_by_key(|point| point.time);
    let fallback_time = raw.first().and_then(|point| point.time).unwrap_or_else(Utc::now);
    for (index, point) in raw.iter_mut().enumerate() {
        if point.time.is_none() {
            point.time = Some(fallback_time + chrono::Duration::seconds(index as i64));
        }
    }
    raw.sort_by_key(|point| point.time);

    if raw.len() < 2 {
        return Err(TelemetryError::NotEnoughPoints);
    }

    let params = sport_params(sport);
    let filtered = reject_outliers(&raw, &params);
    if filtered.len() < 2 {
        return Err(TelemetryError::NotEnoughPoints);
    }

    let smoothed = smooth_positions(&filtered);
    if smoothed.len() < 2 {
        return Err(TelemetryError::NotEnoughPoints);
    }

    let mut points = build_points(&smoothed, &params);
    if points.len() < 2 {
        return Err(TelemetryError::NotEnoughPoints);
    }

    smooth_elevations(&mut points);
    assign_grades(&mut points);
    points[0].distance_m = 0.0;

    let start_time = points[0].recorded_at.unwrap_or(fallback_time);
    let elapsed_seconds = (points
        .last()
        .and_then(|point| point.recorded_at)
        .unwrap_or(start_time)
        - start_time)
        .num_seconds()
        .max(0) as i32;

    let distance_meters = points.last().map(|point| point.distance_m).unwrap_or(0.0);
    let moving_seconds = moving_seconds(&points, &params).round() as i32;
    let avg_speed_mps = if moving_seconds > 0 {
        distance_meters / moving_seconds as f64
    } else {
        0.0
    };
    let max_speed_mps = points
        .iter()
        .map(|point| point.speed_mps)
        .fold(0.0, f64::max);

    let elevations: Vec<f64> = points
        .iter()
        .map(|point| point.elevation.unwrap_or(0.0))
        .collect();
    let (elevation_gain_meters, elevation_loss_meters) =
        smoothing::elevation_gain_loss(&elevations, 1.5);

    let avg_hr = average_i32(points.iter().filter_map(|point| point.heart_rate));
    let max_hr = points.iter().filter_map(|point| point.heart_rate).max();
    let avg_cadence = average_i32(points.iter().filter_map(|point| point.cadence));
    let avg_watts = average_i32(points.iter().filter_map(|point| point.watts));
    let normalized_power = calculate_normalized_power(&points);
    let calories = Some(
        (params.met * 3.5 * weight_kg.max(35.0) / 200.0 * (moving_seconds as f64 / 60.0))
            .round() as i32,
    );
    let relative_effort = calculate_relative_effort(
        &points,
        configured_max_hr.unwrap_or(190),
        params.met,
        moving_seconds,
    );

    let (public_start_index, public_end_index) = match privacy::public_range(&points, zone) {
        Some((start, end)) => (Some(start), Some(end)),
        None => (None, None),
    };

    let public_slice = match (public_start_index, public_end_index) {
        (Some(start), Some(end)) => Some(&points[start..=end]),
        _ => None,
    };

    let route_wkt = privacy::wkt_linestring_z(&points);
    let public_route_wkt = public_slice.and_then(privacy::wkt_linestring_z);
    let encoded_polyline = public_slice.and_then(privacy::encode_polyline);
    let split_list = super::splits::compute(&points);
    let best_efforts = super::efforts::compute(&points);

    Ok(PipelineOutput {
        points,
        start_time,
        elapsed_seconds,
        moving_seconds,
        distance_meters,
        elevation_gain_meters,
        elevation_loss_meters,
        avg_speed_mps,
        max_speed_mps,
        avg_hr,
        max_hr,
        avg_cadence,
        avg_watts,
        normalized_power,
        calories,
        relative_effort,
        route_wkt,
        public_route_wkt,
        encoded_polyline,
        splits: split_list,
        best_efforts,
        public_start_index,
        public_end_index,
    })
}

fn reject_outliers(points: &[RawPoint], params: &SportParams) -> Vec<RawPoint> {
    let mut accepted: Vec<RawPoint> = Vec::with_capacity(points.len());
    accepted.push(points[0].clone());
    let mut previous_speed = 0.0;

    for point in &points[1..] {
        let previous = accepted.last().unwrap();
        let previous_time = previous.time.unwrap();
        let time = point.time.unwrap();
        let dt = (time - previous_time).num_milliseconds() as f64 / 1000.0;

        if dt <= 0.0 {
            continue;
        }

        if point.accuracy_m.unwrap_or(0.0) > 30.0 {
            continue;
        }

        let distance = privacy::haversine_m(previous.lat, previous.lng, point.lat, point.lng);
        let speed = distance / dt;

        if speed > params.max_speed_mps {
            continue;
        }

        if let Some(device_speed) = point.device_speed_mps {
            if device_speed > params.max_speed_mps * 1.25 {
                continue;
            }
        }

        let acceleration = (speed - previous_speed).abs() / dt;
        if dt < 10.0 && acceleration > params.max_acceleration_mps2 {
            continue;
        }

        accepted.push(point.clone());
        previous_speed = speed;
    }

    accepted
}

fn smooth_positions(points: &[RawPoint]) -> Vec<RawPoint> {
    let mut lat_filter = super::kalman::Kalman1D::new(points[0].lat, 4.0);
    let mut lng_filter = super::kalman::Kalman1D::new(points[0].lng, 4.0);
    let mut output = Vec::with_capacity(points.len());
    let mut previous_time = points[0].time.unwrap();

    output.push(points[0].clone());

    for point in &points[1..] {
        let time = point.time.unwrap();
        let dt = (time - previous_time).num_milliseconds() as f64 / 1000.0;
        if dt > 45.0 {
            lat_filter.reset(point.lat);
            lng_filter.reset(point.lng);
        } else {
            lat_filter.predict(dt);
            lng_filter.predict(dt);
            lat_filter.update(point.lat);
            lng_filter.update(point.lng);
        }

        let mut smoothed = point.clone();
        smoothed.lat = lat_filter.position();
        smoothed.lng = lng_filter.position();
        output.push(smoothed);
        previous_time = time;
    }

    output
}

fn build_points(points: &[RawPoint], params: &SportParams) -> Vec<ProcessedPoint> {
    let start_time = points[0].time.unwrap();
    let mut output = Vec::with_capacity(points.len());
    let mut cumulative_distance = 0.0;
    let mut previous: Option<&RawPoint> = None;

    for (index, point) in points.iter().enumerate() {
        let elapsed = (point.time.unwrap() - start_time).num_milliseconds() as f64 / 1000.0;
        let mut speed = 0.0;

        if let Some(prev) = previous {
            let distance =
                privacy::haversine_m(prev.lat, prev.lng, point.lat, point.lng);
            cumulative_distance += distance;
            let dt = (point.time.unwrap() - prev.time.unwrap())
                .num_milliseconds()
                .max(1) as f64
                / 1000.0;
            if dt <= 30.0 {
                speed = distance / dt;
            }
        }

        if speed > params.max_speed_mps {
            speed = params.max_speed_mps;
        }

        output.push(ProcessedPoint {
            point_index: index as i32,
            recorded_at: point.time,
            elapsed_sec: elapsed,
            distance_m: cumulative_distance,
            lat: point.lat,
            lng: point.lng,
            elevation: point.elevation,
            speed_mps: speed,
            grade_percent: 0.0,
            heart_rate: point.heart_rate,
            cadence: point.cadence,
            watts: point.watts,
            temperature_c: point.temperature_c,
            accuracy_m: point.accuracy_m,
        });

        previous = Some(point);
    }

    output
}

fn smooth_elevations(points: &mut [ProcessedPoint]) {
    let mut elevations = Vec::with_capacity(points.len());
    let mut last = points
        .iter()
        .find_map(|point| point.elevation)
        .unwrap_or(0.0);

    for point in points.iter() {
        if let Some(elevation) = point.elevation {
            last = elevation;
        }
        elevations.push(last);
    }

    let smoothed = smoothing::savgol5(&elevations);
    for (point, elevation) in points.iter_mut().zip(smoothed) {
        point.elevation = Some(elevation);
    }
}

fn assign_grades(points: &mut [ProcessedPoint]) {
    let mut previous_grade = 0.0;
    for index in 1..points.len() {
        let delta_distance = points[index].distance_m - points[index - 1].distance_m;
        let delta_elevation = points[index].elevation.unwrap_or(0.0)
            - points[index - 1].elevation.unwrap_or(0.0);
        let grade = if delta_distance >= 0.5 {
            let calculated = smoothing::grade_percent(delta_elevation, delta_distance);
            previous_grade = calculated;
            calculated
        } else {
            previous_grade
        };
        points[index].grade_percent = grade;
    }
}

fn moving_seconds(points: &[ProcessedPoint], params: &SportParams) -> f64 {
    let mut moving = 0.0;
    for pair in points.windows(2) {
        let dt = pair[1].elapsed_sec - pair[0].elapsed_sec;
        if dt <= 0.0 || dt > 30.0 {
            continue;
        }
        if pair[1].speed_mps >= params.stationary_speed_mps {
            moving += dt;
        }
    }
    moving
}

fn average_i32(values: impl Iterator<Item = i32>) -> Option<i32> {
    let values: Vec<i32> = values.filter(|value| *value > 0).collect();
    if values.is_empty() {
        None
    } else {
        Some((values.iter().sum::<i32>() as f64 / values.len() as f64).round() as i32)
    }
}

fn calculate_normalized_power(points: &[ProcessedPoint]) -> Option<i32> {
    let samples: Vec<(f64, f64)> = points
        .iter()
        .filter_map(|point| point.watts.map(|watts| (point.elapsed_sec, watts as f64)))
        .collect();
    if samples.is_empty() {
        return None;
    }

    let mut window_start = 0usize;
    let mut window_sum = 0.0;
    let mut fourth_power_sum = 0.0;
    let mut windows = 0usize;

    for end in 0..samples.len() {
        window_sum += samples[end].1;
        while samples[end].0 - samples[window_start].0 > 30.0 {
            window_sum -= samples[window_start].1;
            window_start += 1;
        }
        let span = samples[end].0 - samples[window_start].0;
        if span >= 25.0 {
            let count = (end - window_start + 1) as f64;
            let average = window_sum / count;
            fourth_power_sum += average.powi(4);
            windows += 1;
        }
    }

    if windows == 0 {
        let average = samples.iter().map(|(_, watts)| watts).sum::<f64>() / samples.len() as f64;
        return Some(average.round() as i32);
    }

    Some((fourth_power_sum / windows as f64).powf(0.25).round() as i32)
}

fn calculate_relative_effort(
    points: &[ProcessedPoint],
    max_hr: i32,
    met: f64,
    moving_seconds: i32,
) -> Option<i32> {
    let hr_samples: Vec<&ProcessedPoint> = points
        .iter()
        .filter(|point| point.heart_rate.is_some())
        .collect();

    if hr_samples.len() < 2 {
        return Some((moving_seconds as f64 / 60.0 * met / 10.0).round().max(1.0) as i32);
    }

    let maximum = max_hr.max(120) as f64;
    let mut effort = 0.0;
    for pair in points.windows(2) {
        let Some(hr) = pair[1].heart_rate else {
            continue;
        };
        let dt = (pair[1].elapsed_sec - pair[0].elapsed_sec).clamp(0.0, 30.0);
        let ratio = (hr as f64 / maximum).clamp(0.0, 1.2);
        effort += (dt / 60.0) * ratio * 0.64 * (1.92 * ratio).exp();
    }

    Some(effort.round().max(1.0) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::parser::synthetic_points;

    #[test]
    fn processes_a_synthetic_route() {
        let output = process(synthetic_points(120), "run", None, 72.0, Some(192)).unwrap();
        assert!(output.distance_meters > 50.0);
        assert!(output.elapsed_seconds >= 119);
        assert!(output.moving_seconds > 0);
        assert!(output.route_wkt.is_some());
        assert!(output.encoded_polyline.is_some());
        assert!(!output.splits.is_empty() || output.distance_meters < 1000.0);
    }
}
