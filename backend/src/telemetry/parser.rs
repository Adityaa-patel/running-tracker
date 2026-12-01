use chrono::{DateTime, Duration, TimeZone, Utc};
use fitparser::{profile::field_types::MesgNum, Value};
use quick_xml::{
    events::{BytesStart, Event},
    Reader,
};

use super::{RawPoint, TelemetryError};

pub fn parse_file(bytes: &[u8], extension: &str) -> Result<Vec<RawPoint>, TelemetryError> {
    match extension.trim_start_matches('.').to_ascii_lowercase().as_str() {
        "gpx" => parse_gpx(bytes),
        "fit" => parse_fit(bytes),
        other => Err(TelemetryError::Parse(format!(
            "unsupported file type '{other}', expected .gpx or .fit"
        ))),
    }
}

pub fn parse_gpx(bytes: &[u8]) -> Result<Vec<RawPoint>, TelemetryError> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(true);

    let mut points = Vec::new();
    let mut current: Option<RawPoint> = None;
    let mut field = String::new();
    let mut synthetic_time = Utc::now();
    let mut synthetic_index = 0i64;

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let name = local_name(&element);
                match name.as_str() {
                    "trkpt" => {
                        current = Some(point_from_attrs(&element));
                    }
                    "ele" | "time" | "hr" | "cad" | "cadence" | "power" | "watts"
                    | "atemp" | "temp" => {
                        field = name;
                    }
                    "hdop" | "accuracy" => {
                        field = name;
                    }
                    _ => {
                        field.clear();
                    }
                }
            }
            Ok(Event::Empty(element)) => {
                if local_name(&element) == "trkpt" {
                    let mut point = point_from_attrs(&element);
                    if point.time.is_none() {
                        point.time = Some(synthetic_time + Duration::seconds(synthetic_index));
                        synthetic_index += 1;
                    }
                    points.push(point);
                }
            }
            Ok(Event::Text(text)) => {
                if let Some(point) = current.as_mut() {
                    let text = text.unescape().unwrap_or_default();
                    let value = text.trim();
                    if value.is_empty() {
                        continue;
                    }

                    match field.as_str() {
                        "ele" => point.elevation = value.parse().ok(),
                        "time" => {
                            if let Ok(parsed) =
                                DateTime::parse_from_rfc3339(value).map(|dt| dt.with_timezone(&Utc))
                            {
                                point.time = Some(parsed);
                            }
                        }
                        "hr" => point.heart_rate = value.parse().ok(),
                        "cad" | "cadence" => point.cadence = value.parse().ok(),
                        "power" | "watts" => point.watts = value.parse().ok(),
                        "atemp" | "temp" => point.temperature_c = value.parse().ok(),
                        "hdop" => {
                            if let Ok(hdop) = value.parse::<f64>() {
                                point.accuracy_m = Some(hdop * 5.0);
                            }
                        }
                        "accuracy" => point.accuracy_m = value.parse().ok(),
                        _ => {}
                    }
                }
            }
            Ok(Event::End(element)) => {
                if element.name().as_ref().ends_with(b"trkpt") {
                    if let Some(mut point) = current.take() {
                        if point.time.is_none() {
                            point.time = Some(synthetic_time + Duration::seconds(synthetic_index));
                            synthetic_index += 1;
                        }
                        points.push(point);
                    }
                }
                field.clear();
            }
            Ok(Event::Eof) => break,
            Err(err) => return Err(TelemetryError::Parse(err.to_string())),
            _ => {}
        }
    }

    if points.len() < 2 {
        return Err(TelemetryError::NotEnoughPoints);
    }

    points.sort_by_key(|point| point.time);
    Ok(points)
}

fn point_from_attrs(element: &BytesStart<'_>) -> RawPoint {
    let mut lat = None;
    let mut lon = None;

    for attr in element.attributes().flatten() {
        let key = String::from_utf8_lossy(attr.key.as_ref()).to_ascii_lowercase();
        if key == "lat" {
            lat = attr.unescape_value().ok().and_then(|v| v.parse().ok());
        } else if key == "lon" || key == "lng" {
            lon = attr.unescape_value().ok().and_then(|v| v.parse().ok());
        }
    }

    RawPoint {
        lat: lat.unwrap_or(0.0),
        lng: lon.unwrap_or(0.0),
        ..Default::default()
    }
}

fn local_name(element: &BytesStart<'_>) -> String {
    let bytes = element.local_name();
    String::from_utf8_lossy(bytes.as_ref()).to_ascii_lowercase()
}

pub fn parse_fit(bytes: &[u8]) -> Result<Vec<RawPoint>, TelemetryError> {
    let records = fitparser::from_bytes(bytes).map_err(|err| {
        TelemetryError::Parse(format!("FIT decode failed: {err}"))
    })?;

    let mut points = Vec::new();

    for record in records {
        if !matches!(record.kind(), MesgNum::Record) {
            continue;
        }

        let mut point = RawPoint::default();

        for field in record.fields() {
            let value = field.value();
            match field.name() {
                "timestamp" => {
                    if let Value::Timestamp(timestamp) = value {
                        point.time = Some(timestamp.with_timezone(&Utc));
                    }
                }
                "position_lat" => {
                    if let Some(raw) = numeric(value) {
                        point.lat = semicircles_to_degrees(raw);
                    }
                }
                "position_long" => {
                    if let Some(raw) = numeric(value) {
                        point.lng = semicircles_to_degrees(raw);
                    }
                }
                "altitude" | "enhanced_altitude" => point.elevation = numeric(value),
                "heart_rate" => point.heart_rate = numeric(value).map(|v| v as i32),
                "cadence" => point.cadence = numeric(value).map(|v| v as i32),
                "power" => point.watts = numeric(value).map(|v| v as i32),
                "temperature" => point.temperature_c = numeric(value),
                "speed" | "enhanced_speed" => point.device_speed_mps = numeric(value),
                "gps_accuracy" => point.accuracy_m = numeric(value),
                _ => {}
            }
        }

        if !(point.lat == 0.0 && point.lng == 0.0) && point.time.is_some() {
            points.push(point);
        }
    }

    if points.len() < 2 {
        return Err(TelemetryError::NotEnoughPoints);
    }

    points.sort_by_key(|point| point.time);
    Ok(points)
}

fn numeric(value: &Value) -> Option<f64> {
    match value {
        Value::Float32(v) => Some(*v as f64),
        Value::Float64(v) => Some(*v),
        Value::SInt8(v) => Some(*v as f64),
        Value::SInt16(v) => Some(*v as f64),
        Value::SInt32(v) => Some(*v as f64),
        Value::SInt64(v) => Some(*v as f64),
        Value::UInt8(v) => Some(*v as f64),
        Value::UInt8z(v) => Some(*v as f64),
        Value::UInt16(v) => Some(*v as f64),
        Value::UInt16z(v) => Some(*v as f64),
        Value::UInt32(v) => Some(*v as f64),
        Value::UInt32z(v) => Some(*v as f64),
        Value::UInt64(v) => Some(*v as f64),
        Value::UInt64z(v) => Some(*v as f64),
        Value::Byte(v) => Some(*v as f64),
        Value::Enum(v) => Some(*v as f64),
        _ => None,
    }
}

fn semicircles_to_degrees(value: f64) -> f64 {
    if value.abs() > 180.0 {
        value * (180.0 / 2_147_483_648.0)
    } else {
        value
    }
}

pub fn synthetic_points(count: usize) -> Vec<RawPoint> {
    let start = Utc.with_ymd_and_hms(2026, 5, 17, 7, 30, 0).unwrap();
    (0..count)
        .map(|index| {
            let t = index as f64;
            RawPoint {
                lat: 45.9237 + (t * 0.00035).sin() * 0.006,
                lng: 6.8694 + t * 0.00042,
                elevation: Some(1035.0 + (t * 0.09).sin() * 42.0 + t * 0.35),
                time: Some(start + Duration::seconds(index as i64)),
                heart_rate: Some(128 + ((t * 0.05).sin() * 18.0) as i32),
                cadence: Some(168 + ((t * 0.08).sin() * 6.0) as i32),
                watts: Some(215 + ((t * 0.04).sin() * 55.0) as i32),
                temperature_c: Some(14.0),
                ..Default::default()
            }
        })
        .collect()
}
