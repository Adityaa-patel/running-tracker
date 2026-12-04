#!/usr/bin/env python3
"""Generate the two demo GPX tracks used by the seed binary.

The routes are synthetic but shaped like real terrain: the Chamonix track
climbs through switchbacks, the Marin track rolls along the headlands. Keeping
the generator in the repo makes it easy to widen or shorten the demos without
hand editing XML.
"""
import math
from datetime import datetime, timedelta, timezone
from pathlib import Path

OUT = Path(__file__).parent


def gpx(name, points, start):
    lines = [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<gpx version="1.1" creator="Veloce seed" xmlns="http://www.topografix.com/GPX/1/1"',
        '     xmlns:gpxtpx="http://www.garmin.com/xmlschemas/TrackPointExtension/v1">',
        f'  <metadata><name>{name}</name></metadata>',
        '  <trk>',
        f'    <name>{name}</name>',
        '    <trkseg>',
    ]
    for i, (lat, lon, ele, hr, cad, power) in enumerate(points):
        stamp = (start + timedelta(seconds=i * 5)).strftime("%Y-%m-%dT%H:%M:%SZ")
        lines += [
            f'      <trkpt lat="{lat:.7f}" lon="{lon:.7f}">',
            f'        <ele>{ele:.1f}</ele>',
            f'        <time>{stamp}</time>',
            '        <extensions>',
            '          <gpxtpx:TrackPointExtension>',
            f'            <gpxtpx:hr>{hr}</gpxtpx:hr>',
            f'            <gpxtpx:cad>{cad}</gpxtpx:cad>',
            f'            <gpxtpx:power>{power}</gpxtpx:power>',
            '          </gpxtpx:TrackPointExtension>',
            '        </extensions>',
            '      </trkpt>',
        ]
    lines += ['    </trkseg>', '  </trk>', '</gpx>']
    return "\n".join(lines) + "\n"


def chamonix():
    start = datetime(2026, 11, 29, 7, 12, tzinfo=timezone.utc)
    points = []
    count = 620
    for i in range(count):
        t = i / count
        # A climb, a short ridge traverse, then a fast descent.
        radius = 0.006 + 0.0025 * math.sin(t * math.pi * 2.0)
        lat = 45.9440 + math.sin(t * 6.2) * radius * 0.32 + t * 0.0038
        lon = 6.8720 + math.cos(t * 6.2) * radius + t * 0.0052
        climb = min(t / 0.58, 1.0)
        descent = max((t - 0.72) / 0.28, 0.0)
        ele = 1215 + climb * 405 + math.sin(t * math.pi * 7) * 12 - descent * 390
        hr = int(139 + 18 * math.sin(t * math.pi * 1.4) + 8 * climb - 7 * descent)
        cad = int(171 + 7 * math.sin(t * math.pi * 3.0))
        power = int(205 + 55 * climb + 28 * math.sin(t * math.pi * 2.3) - 35 * descent)
        points.append((lat, lon, ele, max(hr, 96), max(cad, 140), max(power, 120)))
    return gpx("Chamonix ridge switchbacks", points, start)


def marin():
    start = datetime(2026, 12, 1, 8, 4, tzinfo=timezone.utc)
    points = []
    count = 760
    for i in range(count):
        t = i / count
        # Rolling coastal road with two short climbs and a headland loop.
        lat = 37.8600 + math.sin(t * math.pi * 2.0) * 0.0105 + t * 0.0012
        lon = -122.5750 + t * 0.021 + math.sin(t * math.pi * 4.0) * 0.0025
        climb = math.sin(min(t / 0.42, 1.0) * math.pi) * 190
        climb += math.sin(min(max(t - 0.55, 0.0) / 0.30, 1.0) * math.pi) * 120
        ele = 35 + climb + math.sin(t * math.pi * 11.0) * 4
        speed_bias = 0.5 + 0.5 * math.sin(t * math.pi * 1.3)
        hr = int(126 + speed_bias * 28 + 10 * math.sin(t * math.pi * 3.0))
        cad = int(86 + 8 * math.sin(t * math.pi * 2.0))
        power = int(178 + speed_bias * 92 + 30 * math.sin(t * math.pi * 1.7))
        points.append((lat, lon, ele, max(hr, 96), max(cad, 60), max(power, 95)))
    return gpx("Marin headlands roll", points, start)


if __name__ == "__main__":
    (OUT / "chamonix-ridge.gpx").write_text(chamonix(), encoding="utf-8")
    (OUT / "marin-headlands.gpx").write_text(marin(), encoding="utf-8")
    print("wrote seed tracks")
