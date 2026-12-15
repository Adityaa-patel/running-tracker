/// Five point Savitzky-Golay coefficients for a quadratic fit.
/// The endpoint samples reuse the nearest interior value, which is stable enough
/// for barometric altitude and avoids the ringing that a moving average leaves
/// at the start of a climb.
pub fn savgol5(values: &[f64]) -> Vec<f64> {
    if values.len() < 5 {
        return values.to_vec();
    }

    let coefficients = [-3.0, 12.0, 17.0, 12.0, -3.0];
    let mut output = Vec::with_capacity(values.len());

    for index in 0..values.len() {
        let mut sum = 0.0;
        for (offset, coefficient) in coefficients.iter().enumerate() {
            let sample_index = index as isize + offset as isize - 2;
            sum += extrapolate(values, sample_index) * coefficient;
        }
        output.push(sum / 35.0);
    }

    output
}

/// Linear extrapolation at the ends keeps a straight input straight. Clamping
/// the window instead pulls the first and last samples toward the interior.
fn extrapolate(values: &[f64], index: isize) -> f64 {
    let last = values.len() as isize - 1;
    if index < 0 {
        let first = values[0];
        let second = values.get(1).copied().unwrap_or(first);
        first + index as f64 * (second - first)
    } else if index > last {
        let final_value = values[values.len() - 1];
        let previous = values[values.len().saturating_sub(2)];
        final_value + (index - last) as f64 * (final_value - previous)
    } else {
        values[index as usize]
    }
}

pub fn elevation_gain_loss(elevations: &[f64], deadband_m: f64) -> (f64, f64) {
    if elevations.len() < 2 {
        return (0.0, 0.0);
    }

    let mut gain = 0.0;
    let mut loss = 0.0;
    let mut reference = elevations[0];

    for elevation in &elevations[1..] {
        let delta = elevation - reference;
        if delta >= deadband_m {
            gain += delta;
            reference = *elevation;
        } else if delta <= -deadband_m {
            loss += -delta;
            reference = *elevation;
        }
    }

    (gain, loss)
}

pub fn grade_percent(delta_elevation: f64, delta_distance: f64) -> f64 {
    if delta_distance < 0.5 {
        return 0.0;
    }
    (delta_elevation / delta_distance * 100.0).clamp(-45.0, 45.0)
}

/// Score follows the familiar cycling climb formula: metres climbed weighted by
/// average grade. The bands are intentionally conservative for running segments.
pub fn climb_category(distance_m: f64, avg_grade_percent: f64) -> i32 {
    let score = distance_m * avg_grade_percent.max(0.0);
    match score {
        s if s >= 8000.0 => 5,
        s if s >= 6000.0 => 4,
        s if s >= 4000.0 => 3,
        s if s >= 2500.0 => 2,
        s if s >= 1000.0 => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn savgol_preserves_a_straight_line() {
        let input = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let output = savgol5(&input);
        for (expected, actual) in input.iter().zip(output.iter()) {
            assert!((expected - actual).abs() < 0.001);
        }
    }

    #[test]
    fn deadband_ignores_sensor_noise() {
        let elevations = [100.0, 100.8, 101.2, 100.9, 101.1, 101.4];
        let (gain, loss) = elevation_gain_loss(&elevations, 1.5);
        assert_eq!(gain, 0.0);
        assert_eq!(loss, 0.0);
    }

    #[test]
    fn climb_score_maps_to_hc() {
        assert_eq!(climb_category(12_000.0, 8.0), 5);
        assert_eq!(climb_category(500.0, 2.0), 1);
    }
}
