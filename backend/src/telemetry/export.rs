use chrono::{DateTime, SecondsFormat, Utc};

pub struct GpxPoint {
    pub lat: f64,
    pub lng: f64,
    pub elevation: Option<f64>,
    pub time: DateTime<Utc>,
    pub heart_rate: Option<i32>,
    pub cadence: Option<i32>,
    pub watts: Option<i32>,
}

pub fn render(title: &str, points: &[GpxPoint]) -> String {
    let mut xml = String::with_capacity(points.len() * 260 + 1024);
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str(
        "<gpx version=\"1.1\" creator=\"Veloce\" xmlns=\"http://www.topografix.com/GPX/1/1\" \
         xmlns:gpxtpx=\"http://www.garmin.com/xmlschemas/TrackPointExtension/v1\">\n",
    );
    xml.push_str(&format!("  <metadata><name>{}</name></metadata>\n", escape(title)));
    xml.push_str("  <trk>\n");
    xml.push_str(&format!("    <name>{}</name>\n", escape(title)));
    xml.push_str("    <trkseg>\n");

    for point in points {
        xml.push_str(&format!(
            "      <trkpt lat=\"{:.7}\" lon=\"{:.7}\">\n",
            point.lat, point.lng
        ));
        if let Some(elevation) = point.elevation {
            xml.push_str(&format!("        <ele>{:.2}</ele>\n", elevation));
        }
        xml.push_str(&format!(
            "        <time>{}</time>\n",
            point.time.to_rfc3339_opts(SecondsFormat::Secs, true)
        ));

        if point.heart_rate.is_some() || point.cadence.is_some() || point.watts.is_some() {
            xml.push_str("        <extensions>\n          <gpxtpx:TrackPointExtension>\n");
            if let Some(hr) = point.heart_rate {
                xml.push_str(&format!("            <gpxtpx:hr>{hr}</gpxtpx:hr>\n"));
            }
            if let Some(cadence) = point.cadence {
                xml.push_str(&format!("            <gpxtpx:cad>{cadence}</gpxtpx:cad>\n"));
            }
            if let Some(watts) = point.watts {
                xml.push_str(&format!("            <gpxtpx:power>{watts}</gpxtpx:power>\n"));
            }
            xml.push_str("          </gpxtpx:TrackPointExtension>\n        </extensions>\n");
        }

        xml.push_str("      </trkpt>\n");
    }

    xml.push_str("    </trkseg>\n  </trk>\n</gpx>\n");
    xml
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
