use serde::{Deserialize, Serialize};

use super::pipeline::ProcessedPoint;

pub const EFFORT_DISTANCES: [f64; 5] = [1_000.0, 5_000.0, 10_000.0, 21_097.5, 42_195.0];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BestEffort {
    pub distance_meters: f64,
    pub elapsed_seconds: f64,
}

/// Find the fastest time over each standard distance by sliding a window over
/// the cumulative stream distance. The window start is an exact sample; the
/// finish is linearly interpolated between the two samples that straddle the
/// target distance.
pub fn compute(points: &[ProcessedPoint]) -> Vec<BestEffort> {
    if points.len() < 2 {
        return Vec::new();
    }

    let total_distance = points.last().map(|point| point.distance_m).unwrap_or(0.0);
    let mut efforts = Vec::new();

    for target in EFFORT_DISTANCES {
        if total_distance < target {
            continue;
        }

        let mut end = 1usize;
        let mut best: Option<f64> = None;

        for start in 0..points.len() - 1 {
            let start_distance = points[start].distance_m;
            let end_distance = start_distance + target;
            if end_distance > total_distance {
                break;
            }

            if end <= start {
                end = start + 1;
            }
            while end < points.len() - 1 && points[end].distance_m < end_distance {
                end += 1;
            }

            let finish_time = interpolate_time(points, end, end_distance);
            let duration = finish_time - points[start].elapsed_sec;
            if duration > 0.0 {
                best = Some(best.map_or(duration, |current| current.min(duration)));
            }
        }

        if let Some(elapsed_seconds) = best {
            efforts.push(BestEffort {
                distance_meters: target,
                elapsed_seconds,
            });
        }
    }

    efforts
}

fn interpolate_time(points: &[ProcessedPoint], index: usize, distance: f64) -> f64 {
    if index == 0 {
        return points[0].elapsed_sec;
    }

    let left = &points[index - 1];
    let right = &points[index];
    let span = right.distance_m - left.distance_m;
    if span <= f64::EPSILON {
        return right.elapsed_sec;
    }

    let ratio = ((distance - left.distance_m) / span).clamp(0.0, 1.0);
    left.elapsed_sec + (right.elapsed_sec - left.elapsed_sec) * ratio
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(distance: f64, elapsed: f64) -> ProcessedPoint {
        ProcessedPoint {
            distance_m: distance,
            elapsed_sec: elapsed,
            ..Default::default()
        }
    }

    #[test]
    fn finds_a_constant_speed_5k() {
        let points: Vec<_> = (0..=50)
            .map(|step| point(step as f64 * 100.0, step as f64 * 25.0))
            .collect();
        let efforts = compute(&points);
        let five_k = efforts
            .iter()
            .find(|effort| effort.distance_meters == 5_000.0)
            .expect("5k effort");
        assert!((five_k.elapsed_seconds - 1_250.0).abs() < 0.1);
    }

    #[test]
    fn ignores_distances_beyond_the_track() {
        let points = vec![point(0.0, 0.0), point(2_000.0, 600.0)];
        let efforts = compute(&points);
        assert!(efforts.iter().all(|effort| effort.distance_meters <= 2_000.0));
        assert_eq!(efforts.len(), 1);
    }
}
