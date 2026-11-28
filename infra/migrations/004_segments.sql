CREATE TABLE segments (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    creator_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name VARCHAR(140) NOT NULL,
    sport_type VARCHAR(24) NOT NULL
        CHECK (sport_type IN ('run', 'trail_run', 'ride', 'gravel_ride', 'mtb', 'hike', 'walk', 'swim')),
    distance_meters DOUBLE PRECISION NOT NULL CHECK (distance_meters > 0),
    elevation_gain_meters DOUBLE PRECISION NOT NULL DEFAULT 0,
    avg_grade_percent DOUBLE PRECISION NOT NULL DEFAULT 0,
    climb_category INT NOT NULL DEFAULT 0 CHECK (climb_category BETWEEN 0 AND 5),
    segment_geom GEOMETRY(LineString, 4326) NOT NULL,
    start_point GEOGRAPHY(Point, 4326) NOT NULL,
    end_point GEOGRAPHY(Point, 4326) NOT NULL,
    is_hazardous BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX segments_geom_idx ON segments USING GIST (segment_geom);
CREATE INDEX segments_sport_idx ON segments (sport_type);

CREATE TABLE segment_efforts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    segment_id UUID NOT NULL REFERENCES segments(id) ON DELETE CASCADE,
    activity_id UUID NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    start_index INT NOT NULL CHECK (start_index >= 0),
    end_index INT NOT NULL CHECK (end_index >= start_index),
    elapsed_seconds DOUBLE PRECISION NOT NULL CHECK (elapsed_seconds > 0),
    avg_speed_mps DOUBLE PRECISION NOT NULL,
    avg_watts INT,
    avg_hr INT,
    pr_rank INT CHECK (pr_rank BETWEEN 1 AND 3),
    is_kom BOOLEAN NOT NULL DEFAULT FALSE,
    achieved_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (segment_id, activity_id, start_index)
);

CREATE INDEX segment_efforts_activity_idx ON segment_efforts (activity_id);
CREATE INDEX segment_efforts_user_idx ON segment_efforts (user_id, achieved_at DESC);
CREATE INDEX segment_efforts_leaderboard_idx
ON segment_efforts (segment_id, elapsed_seconds ASC);
