use super::{pipeline::ProcessedPoint, PrivacyZone};

const EARTH_RADIUS_M: f64 = 6_371_008.8;

pub fn haversine_m(lat1: f64, lng1: f64, lat2: f64, lng2: f64) -> f64 {
    let phi1 = lat1.to_radians();
    let phi2 = lat2.to_radians();
    let d_phi = (lat2 - lat1).to_radians();
    let d_lambda = (lng2 - lng1).to_radians();

    let a = (d_phi / 2.0).sin().powi(2)
        + phi1.cos() * phi2.cos() * (d_lambda / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * a.sqrt().atan2((1.0 - a).sqrt())
}

/// Returns the inclusive index range that may be published. The first and last
/// points that still fall inside the privacy circle are removed, while the full
/// route remains in `route_geom` for the owner.
pub fn public_range(
    points: &[ProcessedPoint],
    zone: Option<&PrivacyZone>,
) -> Option<(usize, usize)> {
    if points.is_empty() {
        return None;
    }

    let Some(zone) = zone else {
        return Some((0, points.len() - 1));
    };

    let inside = |point: &ProcessedPoint| {
        haversine_m(point.lat, point.lng, zone.lat, zone.lng) <= zone.radius_m
    };

    let mut start = 0;
    while start < points.len() && inside(&points[start]) {
        start += 1;
    }

    let mut end = points.len() as isize - 1;
    while end >= 0 && inside(&points[end as usize]) {
        end -= 1;
    }

    if start >= points.len() || end < 0 || start as isize > end {
        return None;
    }

    let end = end as usize;
    if end <= start {
        return None;
    }

    Some((start, end))
}

pub fn wkt_linestring_z(points: &[ProcessedPoint]) -> Option<String> {
    if points.len() < 2 {
        return None;
    }

    let mut wkt = String::with_capacity(points.len() * 32 + 24);
    wkt.push_str("LINESTRING Z (");
    for (index, point) in points.iter().enumerate() {
        if index > 0 {
            wkt.push(',');
        }
        let elevation = point.elevation.unwrap_or(0.0);
        wkt.push_str(&format!(
            "{:.7} {:.7} {:.2}",
            point.lng, point.lat, elevation
        ));
    }
    wkt.push(')');
    Some(wkt)
}

/// Google encoded polyline, precision 5. Encoding it here keeps the response
/// independent of the geometry crate version and avoids allocating a second
/// LineString for every feed request.
pub fn encode_polyline(points: &[ProcessedPoint]) -> Option<String> {
    if points.len() < 2 {
        return None;
    }

    let mut output = String::with_capacity(points.len() * 6);
    let mut previous_lat = 0i64;
    let mut previous_lng = 0i64;

    for point in points {
        let lat = (point.lat * 100_000.0).round() as i64;
        let lng = (point.lng * 100_000.0).round() as i64;
        encode_value(lat - previous_lat, &mut output);
        encode_value(lng - previous_lng, &mut output);
        previous_lat = lat;
        previous_lng = lng;
    }

    Some(output)
}

fn encode_value(value: i64, output: &mut String) {
    let mut shifted = if value < 0 {
        !(value << 1)
    } else {
        value << 1
    };

    while shifted >= 0x20 {
        let chunk = ((0x20 | (shifted & 0x1f)) as u8) + 63;
        output.push(chunk as char);
        shifted >>= 5;
    }
    output.push(((shifted as u8) + 63) as char);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polyline_matches_google_example() {
        let points = vec![
            ProcessedPoint { lat: 38.5, lng: -120.2, ..Default::default() },
            ProcessedPoint { lat: 40.7, lng: -120.95, ..Default::default() },
            ProcessedPoint { lat: 43.252, lng: -126.453, ..Default::default() },
        ];
        assert_eq!(
            encode_polyline(&points).unwrap(),
            "_p~iF~ps|U_ulLnnqC_mqNvxq`@"
        );
    }

    #[test]
    fn distance_is_reasonable() {
        let metres = haversine_m(45.9237, 6.8694, 45.9247, 6.8694);
        assert!((metres - 111.2).abs() < 2.0);
    }
}
