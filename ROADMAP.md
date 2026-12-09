# Veloce status and scope

This file is the honest map of what is built, what is partial, and what needs a
different kind of work. The rule for the app is simple: **anything in the
navigation is backed by an API route and a database or object store.** Unbuilt
features do not get placeholder screens.

## Working end to end

- Email/password registration and login, Argon2id hashes, JWT access tokens,
  rotating refresh cookies.
- GPX and FIT upload, manual workouts, live WebSocket recording.
- Telemetry parsing, spike rejection, Kalman smoothing, auto-pause detection,
  elevation deadband, privacy clipping, splits, encoded polylines.
- Public activity feed, kudos, comments, activity photos, activity editing,
  sharing, GPX export.
- Follows, follow requests with accept/decline, follower and following lists,
  athlete search.
- Distance best efforts at 1K, 5K, 10K, half, and marathon, computed from the
  stream and shown on profiles.
- Month calendar with daily activity entries and monthly totals.
- Segments: creation, backfill, PostGIS matching, PR ranks, KOM flags, Redis
  leaderboards.
- Clubs with weekly leaderboards; challenges with join and automatic progress.
- Goals for distance, elevation, moving time, and activity count.
- Notifications for follows, follow requests, kudos, comments, and KOM changes.
- Gear mileage tracking, privacy zones, profile stats, 52-week training log.
- Personal and public heatmaps through PostGIS functions and Martin.
- 3D activity inspector with synchronized chart scrubbing, replay, splits,
  matched segments, and segment creation.
- Tauri v2 shell with mobile geolocation capabilities.

## Built, but needs production verification

These are implemented in code but have not been exercised against the running
stack in this environment.

- Rust backend compilation. No Rust toolchain was available while the code was
  written.
- PostgreSQL/PostGIS migrations, Timescale hypertable, compression policy.
- Martin function source, MinIO public photo prefix, Redis leaderboards.
- Svelte production build and `svelte-check`.
- Tauri desktop and mobile builds. `tauri android init` or `tauri ios init` is
  still required, plus real-device GPS testing.
- The smoke script `scripts/smoke.ps1` has not been run.
- Privacy-zone clipping against real GPX files with start/end inside the zone.
- Segment matching rate and heatmap tile latency at realistic data volume.

## Partial

These exist but do not yet cover the full behavior a mature app would have.

- **Photos** keep the original upload. There is no resize pipeline, EXIF
  stripping, moderation queue, or gallery pagination.
- **Notifications** are in-app and polled. There is no WebSocket/SSE push,
  email, or native push notification.
- **Challenges** can be joined and progress updates. There is no challenge
  creation screen, admin lifecycle, or badge issuance.
- **Clubs** have create/join and leaderboards. There is no approval flow for
  private clubs or member administration.
- **Segments** can be created and backfilled. There is no edit/delete, hazard
  confirmation, or moderation.
- **Search** covers athletes only. Activities, segments, and clubs are not
  searchable.
- **Export** is GPX. FIT export and bulk export are not implemented.
- **Units** are metric only. Imperial formatting is not implemented across the
  client.
- **Calendar** shows activities and totals but has no planned workouts or
  drag-to-reschedule.
- **Training plans** are not started. There is no plan model, scheduling, or
  adaptive coaching.
- **Route planning** is not started. Heatmaps and segment exploration are not
  navigation.
- **Live segments** during recording are not implemented. Segment matching is
  an after-the-fact worker.
- **Audio cues** and voice coaching are not implemented. Those belong in the
  native shell, not the web view.
- **Best efforts** are distance-only and calculated from imported streams.
  Manual workouts do not produce them, and there is no age/weight grading or
  race prediction.
- **Account lifecycle** is missing email verification, password reset, account
  deletion, and session/device management.
- **Abuse controls** are missing block, mute, report, and content moderation.
- **Rate limiting** is missing. Add it before exposing registration or uploads
  to the public internet.

## Not implemented

These need integrations or work that is larger than a UI route.

- **Health platform sync.** Apple HealthKit, Android Health Connect, Google Fit,
  Garmin Connect, and Wahoo require native permissions, OAuth credentials, and a
  device/brand test matrix.
- **Wearable companion apps.** No watch app or BLE sensor pairing.
- **Turn-by-turn navigation** with offline maps and rerouting.
- **Native push notifications** for follows, kudos, comments, and KOM events.
- **Social graph imports** from Strava, Instagram, or contacts.
- **Full offline mode.** The recorder buffers points in IndexedDB, but the app
  does not cache maps, feed pages, or activity detail for offline use.
- **Multi-language and imperial-first locales.**
- **Payments, subscriptions, and premium features.**
- **Public API, OAuth provider, and webhooks for third parties.**

## Where future work goes

- New database state: `infra/migrations/` with the next sequential number.
- New API endpoints: `backend/src/routes/` and one line in `routes/mod.rs`.
- Activity-derived side effects: `backend/src/ingest.rs`.
- Segment-derived side effects: `backend/src/segments/`.
- New screens: `app/src/routes/<feature>/+page.svelte`.
- Shared client state: `app/src/lib/`.
- Native-only behavior: `app/src-tauri/` with capabilities updated before use.

No feature gets a nav entry until it has a route and persistence. That keeps the
app from looking broader than it is.

## Verification

```powershell
# API + migrations are up and seeded
powershell -ExecutionPolicy Bypass -File .\scripts\smoke.ps1

# Backend unit tests
cd backend
cargo test

# Client type check and build
cd ..\app
npm run check
npm run build
```

The smoke script checks health, login, feed, goals, notifications, athlete
search, and activity detail. Extend it when a feature becomes part of the
critical path.
