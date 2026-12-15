CREATE TABLE activities (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    gear_id UUID REFERENCES gear(id) ON DELETE SET NULL,
    title VARCHAR(140) NOT NULL,
    description TEXT,
    sport_type VARCHAR(24) NOT NULL
        CHECK (sport_type IN ('run', 'trail_run', 'ride', 'gravel_ride', 'mtb', 'hike', 'walk', 'swim')),
    visibility VARCHAR(16) NOT NULL DEFAULT 'public'
        CHECK (visibility IN ('public', 'followers', 'private')),
    start_time TIMESTAMPTZ NOT NULL,
    timezone VARCHAR(64) NOT NULL DEFAULT 'UTC',
    elapsed_seconds INT NOT NULL CHECK (elapsed_seconds >= 0),
    moving_seconds INT NOT NULL CHECK (moving_seconds >= 0),
    distance_meters DOUBLE PRECISION NOT NULL CHECK (distance_meters >= 0),
    elevation_gain_meters DOUBLE PRECISION NOT NULL DEFAULT 0,
    elevation_loss_meters DOUBLE PRECISION NOT NULL DEFAULT 0,
    avg_speed_mps DOUBLE PRECISION NOT NULL DEFAULT 0,
    max_speed_mps DOUBLE PRECISION NOT NULL DEFAULT 0,
    avg_hr INT,
    max_hr INT,
    avg_cadence INT,
    avg_watts INT,
    normalized_power INT,
    calories INT,
    relative_effort INT,
    route_geom GEOMETRY(LineStringZ, 4326),
    public_route_geom GEOMETRY(LineStringZ, 4326),
    encoded_polyline TEXT,
    splits_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    raw_file_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TRIGGER activities_touch_updated_at
BEFORE UPDATE ON activities
FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE INDEX activities_user_start_idx ON activities (user_id, start_time DESC, id DESC);
CREATE INDEX activities_start_idx ON activities (start_time DESC, id DESC);
CREATE INDEX activities_route_geom_idx ON activities USING GIST (route_geom);
CREATE INDEX activities_public_route_geom_idx ON activities USING GIST (public_route_geom);
CREATE INDEX activities_public_feed_idx ON activities (start_time DESC, id DESC)
WHERE visibility = 'public';

CREATE TABLE activity_streams (
    activity_id UUID NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
    point_index INT NOT NULL CHECK (point_index >= 0),
    recorded_at TIMESTAMPTZ NOT NULL,
    elapsed_sec DOUBLE PRECISION NOT NULL CHECK (elapsed_sec >= 0),
    location GEOGRAPHY(Point, 4326) NOT NULL,
    elevation_m DOUBLE PRECISION,
    speed_mps DOUBLE PRECISION,
    grade_percent DOUBLE PRECISION,
    heart_rate INT,
    cadence INT,
    watts INT,
    temperature_c DOUBLE PRECISION,
    PRIMARY KEY (activity_id, recorded_at, point_index)
);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'timescaledb') THEN
        PERFORM create_hypertable(
            'activity_streams',
            'recorded_at',
            chunk_time_interval => INTERVAL '7 days',
            if_not_exists => TRUE,
            migrate_data => TRUE
        );
    END IF;
END
$$;

CREATE INDEX activity_streams_activity_idx
ON activity_streams (activity_id, point_index);
CREATE INDEX activity_streams_recorded_idx
ON activity_streams (recorded_at DESC);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'timescaledb') THEN
        EXECUTE 'ALTER TABLE activity_streams SET (
            timescaledb.compress,
            timescaledb.compress_segmentby = ''activity_id'',
            timescaledb.compress_orderby = ''recorded_at''
        )';
        PERFORM add_compression_policy('activity_streams', INTERVAL '90 days', if_not_exists => TRUE);
    END IF;
END
$$;

CREATE TABLE live_sessions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    activity_id UUID UNIQUE NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    beacon_token VARCHAR(128) UNIQUE NOT NULL,
    status VARCHAR(12) NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'finished', 'expired')),
    started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at TIMESTAMPTZ,
    last_point_at TIMESTAMPTZ
);

CREATE INDEX live_sessions_token_idx ON live_sessions (beacon_token) WHERE status = 'active';
