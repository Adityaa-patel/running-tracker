use serde::{Deserialize, Serialize};

use super::pipeline::ProcessedPoint;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Split {
    pub unit: String,
    pub index: i32,
    pub distance_m: f64,
    pub elapsed_seconds: f64,
    pub pace_sec_per_unit: f64,
    pub elevation_delta_m: f64,
    pub avg_hr: Option<f64>,
    pub partial: bool,
}

pub fn compute(points: &[ProcessedPoint]) -> Vec<Split> {
    if points.len() < 2 {
        return Vec::new();
    }

    let total_distance = points.last().map(|point| point.distance_m).unwrap_or(0.0);
    let mut splits = Vec::new();
    for (unit, step) in [("km", 1_000.0), ("mi", 1_609.344)] {
        splits.extend(compute_unit(points, total_distance, unit, step));
    }
    splits
}

fn compute_unit(
    points: &[ProcessedPoint],
    total_distance: f64,
    unit: &str,
    step: f64,
) -> Vec<Split> {
    let mut splits = Vec::new();
    let mut previous_distance = 0.0;
    let mut previous_elapsed = points[0].elapsed_sec;
    let mut previous_elevation = points[0].elevation.unwrap_or(0.0);
    let mut target = step;
    let mut index = 1;

    while target <= total_distance + 0.01 {
        if let Some((elapsed, elevation, avg_hr)) =
            interpolate_at(points, target, previous_distance)
        {
            let split_distance = target - previous_distance;
            let split_elapsed = (elapsed - previous_elapsed).max(0.0);
            splits.push(Split {
                unit: unit.to_string(),
                index,
                distance_m: split_distance,
                elapsed_seconds: split_elapsed,
                pace_sec_per_unit: if split_distance > 0.0 {
                    split_elapsed / (split_distance / step)
                } else {
                    0.0
                },
                elevation_delta_m: elevation - previous_elevation,
                avg_hr,
                partial: false,
            });
            previous_distance = target;
            previous_elapsed = elapsed;
            previous_elevation = elevation;
        }
        target += step;
        index += 1;
    }

    let remainder = total_distance - previous_distance;
    if remainder > 25.0 {
        let last = points.last().unwrap();
        let elapsed = last.elapsed_sec;
        let elevation = last.elevation.unwrap_or(previous_elevation);
        let window = points
            .iter()
            .filter(|point| point.distance_m >= previous_distance);
        let avg_hr = average_hr(window);
        let split_elapsed = (elapsed - previous_elapsed).max(0.0);
        splits.push(Split {
            unit: unit.to_string(),
            index,
            distance_m: remainder,
            elapsed_seconds: split_elapsed,
            pace_sec_per_unit: if remainder > 0.0 {
                split_elapsed / (remainder / step)
            } else {
                0.0
            },
            elevation_delta_m: elevation - previous_elevation,
            avg_hr,
            partial: true,
        });
    }

    splits
}

fn interpolate_at(
    points: &[ProcessedPoint],
    target: f64,
    window_start: f64,
) -> Option<(f64, f64, Option<f64>)> {
    for index in 1..points.len() {
        let left = &points[index - 1];
        let right = &points[index];
        if right.distance_m < target {
            continue;
        }

        let span = right.distance_m - left.distance_m;
        let ratio = if span <= f64::EPSILON {
            0.0
        } else {
            ((target - left.distance_m) / span).clamp(0.0, 1.0)
        };

        let elapsed = left.elapsed_sec + (right.elapsed_sec - left.elapsed_sec) * ratio;
        let elevation = left.elevation.unwrap_or(0.0)
            + (right.elevation.unwrap_or(0.0) - left.elevation.unwrap_or(0.0)) * ratio;
        let avg_hr = average_hr(
            points
                .iter()
                .filter(|point| point.distance_m >= window_start && point.distance_m <= target),
        );
        return Some((elapsed, elevation, avg_hr));
    }
    None
}

fn average_hr<'a>(points: impl Iterator<Item = &'a ProcessedPoint>) -> Option<f64> {
    let values: Vec<f64> = points
        .filter_map(|point| point.heart_rate.map(|hr| hr as f64))
        .collect();
    if values.is_empty() {
        None
    } else {
        Some(values.iter().sum::<f64>() / values.len() as f64)
    }
}
