# Veloce

Veloce is a self-hosted activity tracker for runners and cyclists. You import a
`.gpx` or `.fit`, it cleans the GPS trace, stores the raw file, matches segments,
updates gear mileage, and renders the result as a topographic map with a
scrubbable telemetry ribbon. There is also a live recorder with a public beacon
link for the "send this to someone before I head out" case.

The name is just Italian for fast. The UI is meant to feel like a bike computer,
not a dashboard.

Scope is tracked in [`ROADMAP.md`](./ROADMAP.md). Anything in the navigation is
backed by an API route and persistence. Partial or unbuilt features live there,
not in a placeholder screen.

```
GPX / FIT / live points
        │
        ▼
  parse + validate
        │
  spike rejection ──► Kalman lat/lng ──► elevation deadband
        │
  privacy clip (start/end)
        │
        ├──► activities.route_geom + public_route_geom
        ├──► activity_streams (Timescale hypertable)
        ├──► splits_json
        └──► segment worker ──► PostGIS matching ──► Redis sorted set
                                    │
MapLibre ◄── Martin ◄── get_heatmap_tiles ◄── public_route_geom
```

## What is in the box

- **Rust API** (`backend`) built on Axum, Tokio, SQLx, Postgres/PostGIS,
  TimescaleDB, Redis, and MinIO. Auth is Argon2id plus short-lived JWTs and
  rotating refresh tokens that live in HttpOnly cookies.
- **Geospatial schema** (`infra/migrations`) with geography columns, GIST
  indexes, a Timescale hypertable, segment effort tables, clubs, challenges,
  privacy zones, and the `get_heatmap_tiles` MVT function.
- **Tile pipeline** (`infra/martin`) that serves the heatmap directly from
  PostGIS. Martin calls the function, the function clips to the tile envelope,
  simplifies by zoom, and returns MVT.
- **Client** (`app`) built with SvelteKit, MapLibre GL JS, and Tauri v2. The same
  routes run in a browser and in the desktop/mobile shell. The recorder uses the
  Tauri geolocation plugin when available and falls back to the browser
  geolocation API or a built-in route simulator.
- **Seed data** (`backend/src/bin/seed.rs`) with two synthetic but terrain-shaped
  routes in Chamonix and Marin, demo athletes, gear, clubs, challenges, segments,
  efforts, kudos, and comments.
- **Goals, notifications, photos, search, follower lists, and sharing** are wired
  end to end. Goals recalculate from activities, notifications are created by
  follows/kudos/comments/KOM changes, photos are uploaded to MinIO, and athletes
  can be searched by username or display name.

## Stack notes

**Rust and PostGIS for the things that should not be approximate.** GPS
processing is a chain of explicit decisions: reject points over a sport-specific
speed, run a constant-velocity Kalman filter over latitude and longitude, smooth
altitude with a five-point Savitzky-Golay kernel, then accumulate climbing only
after a 1.5 m deadband. Those choices are in `backend/src/telemetry/` and can be
read without chasing a dependency.

**TimescaleDB for the stream.** Every point is a row keyed by activity, time, and
point index. That makes the raw trace queryable by time, keeps the activity table
small, and gives compression a natural partition key.

**Martin for tiles.** The heatmap does not go through the API. `get_heatmap_tiles`
takes `(z, x, y, query_params)`, filters public traces, simplifies in Web Mercator,
and returns `ST_AsMVT`. Personal heatmaps use a separate authenticated API route
and a different SQL function, so a private route can never be requested by id
from the public tile server. MapLibre asks Martin, or the API for personal tiles,
directly.

**Redis for two jobs.** Segment leaderboards are sorted sets (`ZADD ... LT CH` so
a slower repeat never overwrites a personal best). Live beacons use Pub/Sub, which
lets an unauthenticated viewer watch a signed token without touching the database
on every point.

**One local folder, no ORM.** SQL is written where it runs. Geometry stays in
PostGIS. The Rust side passes WKT for routes and uses `ST_AsGeoJSON` for segment
responses.

## Repository layout

```
backend/
  src/
    auth/          Argon2, JWT access tokens, refresh rotation, extractors
    telemetry/     GPX/FIT parsing, Kalman filter, smoothing, privacy, splits
    segments/      PostGIS matcher, Redis leaderboard helpers
    routes/        REST handlers, visibility and privacy checks
    ingest.rs      activity insert, stream batch, gear and challenge updates
    ws/            live point socket and beacon relay
    bin/seed.rs    demo data generator
  Cargo.toml
infra/
  docker-compose.yml
  martin/config.yaml
  migrations/      001 extensions through 008 best efforts
  seed/            generated GPX routes and the generator
app/
  src/routes/      feed, upload, recorder, activity, segments, heatmap, ...
  src/lib/         API client, recorder, IndexedDB buffer, map style, components
  src-tauri/       Tauri v2 shell and mobile capabilities
```

## Running it

Short version: Docker for Postgres, Valkey, MinIO, and Martin. Cargo for the API.
Node for the client.

1. **Environment**

   ```powershell
   Copy-Item .env.example .env
   Copy-Item app\.env.example app\.env
   ```

   Change `JWT_SECRET` before this is exposed to anything other than localhost.

2. **Infrastructure**

   ```powershell
   docker compose --env-file .env -f infra/docker-compose.yml up -d
   ```

   The migrations run from `/docker-entrypoint-initdb.d` on a fresh Postgres
   volume. If you change a migration after the volume exists, recreate the
   volume or apply the SQL manually.

3. **API**

   ```powershell
   cd backend
   Copy-Item ..\.env .env
   cargo run
   ```

   The server listens on `http://localhost:8080`. `GET /healthz` is a quick
   check.

4. **Seed**

   ```powershell
   cd backend
   cargo run --bin seed
   ```

   Demo accounts (password `veloce-demo`):

   | login | name | usual terrain |
   | --- | --- | --- |
   | `lena` | Lena Voss | Chamonix trail |
   | `ines` | Ines Roux | Chamonix trail |
   | `marc` | Marc Alder | Marin headlands |
   | `tom` | Tom Ibarra | Marin headlands |

5. **Client**

   ```powershell
   cd app
   npm install
   npm run dev
   ```

   Open `http://localhost:5173`. For the native shell:

   ```powershell
   npm run tauri dev
   ```

   On mobile, run `npx tauri android init` or `npx tauri ios init` once, then
   `npm run tauri android dev` or `npm run tauri ios dev`. The geolocation
   permissions are already declared in `app/src-tauri/capabilities/mobile.json`.

## What each screen does

- **Feed** (`/`): followed athletes and club members, keyset cursor pagination,
  real kudos and comments. Route thumbnails are drawn from the stored polyline,
  not a screenshot.
- **Upload** (`/upload`): multipart `.gpx`/`.fit`, or a manual workout. File
  uploads keep the original in MinIO under `raw-telemetry/{user}/{activity}`.
- **Recorder** (`/record`): starts a live activity, opens a WebSocket, buffers
  points in IndexedDB, flushes every three seconds, and exposes a hold-to-finish
  control so a phone in a pocket does not end the ride early.
- **Beacon** (`/beacon/:token`): no account required. It reads the signed token,
  shows the live trail, battery, elapsed time, and pace, and closes when the
  athlete finishes.
- **Activity** (`/activities/:id`): 3D terrain, route color by pace/grade/heart,
  synchronized chart scrubbing, flythrough replay, splits, matched segments,
  segment creation, owner editing of title, sport, visibility and gear, GPX export.
- **Segments** (`/explore`, `/segments/:id`): bbox search over the PostGIS line
  index, climb category, leaderboard filters, KOM marking.
- **Heatmap** (`/heatmap`): Martin MVT layer for public traces, an authenticated
  API tile route for the personal layer, per-sport.
- **Profile** (`/athletes/:username`): 52-week training log, personal bests,
  gear mileage, recent activities, follow state, follower and following lists.
- **Calendar** (`/calendar`): month grid with daily activities and monthly
  distance, climbing, moving time, and activity totals.
- **People** (`/people`): athlete search by username or display name.
- **Goals** (`/goals`): weekly, monthly, and yearly distance, climbing, moving-time,
  or activity-count targets with live progress.
- **Notifications** (`/notifications`): follows, follow requests with accept/decline,
  kudos, comments, and segment records. The header badge polls the same endpoint.
- **Settings** (`/settings`): athlete metrics, privacy zone, gear.
- **Clubs and challenges** (`/clubs`, `/challenges`): weekly club boards and
  progress that updates from activity ingestion.

## How the geospatial parts work

### Privacy clipping

A route is stored twice. `route_geom` keeps the exact LineStringZ for the owner.
`public_route_geom` is built only after the first and last points inside
`privacy_zone_center` (radius 100 to 1000 m) are removed. The encoded polyline
and every heatmap tile read the public geometry. Viewers other than the owner
also get their stream points clipped before serialization, so the map and the
chart tell the same story.

### Segment matching

1. Bounding-box candidates: `segment_geom && ST_Expand(route_geom, 0.0005)`.
2. Endpoint proximity: `ST_DWithin(route_geom::geography, start_point, 20)` and
   the same for the finish.
3. Direction: `ST_LineLocatePoint` gives fractions; require `f_start < f_end`.
4. Shape: `ST_LineSubstring` extracts the ridden portion and at least 92% of its
   length must fall inside `ST_Buffer(segment_geom::geography, 20)`.
5. Timing: fractions map back to stream indices, then timestamps are linearly
   interpolated to millisecond precision.
6. Ranking: the effort is inserted, personal ranks are recomputed for that user,
   and the Redis sorted set is updated with `LT` so only a faster time wins.

### Heatmap tiles

Public requests read only `visibility = 'public'`. Personal heatmaps do not call
this function. The client requests `/api/v1/heatmap/{z}/{x}/{y}`, the API checks
the JWT, and `get_personal_heatmap_tiles` reads that user's own routes, including
followers-only and private ones. Geometry is simplified less as zoom increases,
then packed with `ST_AsMVT`.

## Design

The interface uses a single signal color, hairline borders, no shadows, and
tabular numerals everywhere. The token set is in `app/src/app.css` and switches
between Alpinist Paper and Night Cockpit. MapLibre uses a stripped monochrome
style in `app/src/lib/mapStyle.ts`, not default OSM tiles. Fonts are Archivo and
IBM Plex Mono.

This is deliberate. A telemetry app should look like an instrument, not a SaaS
landing page.

## Tests and checks

- Rust unit tests live beside the Kalman filter, smoothing, polyline encoder,
  and pipeline (`cargo test` in `backend`).
- The client type-checks with `npm run check` and builds with `npm run build`.
- `scripts/smoke.ps1` exercises health, login, feed, goals, notifications,
  athlete search, and one activity detail against a running API:

  ```powershell
  powershell -ExecutionPolicy Bypass -File .\scripts\smoke.ps1
  ```

- There is no browser test suite yet. The recorder is the obvious place to add
  one, since it has permission, offline, and reconnect states that are hard to
  eyeball.

## License

MIT. See `LICENSE`.
