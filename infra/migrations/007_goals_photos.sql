CREATE TABLE goals (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title VARCHAR(120) NOT NULL,
    metric VARCHAR(32) NOT NULL
        CHECK (metric IN ('distance_meters', 'elevation_gain_meters', 'moving_seconds', 'activity_count')),
    period VARCHAR(12) NOT NULL
        CHECK (period IN ('week', 'month', 'year')),
    sport_type VARCHAR(24)
        CHECK (sport_type IS NULL OR sport_type IN ('run', 'trail_run', 'ride', 'gravel_ride', 'mtb', 'hike', 'walk', 'swim')),
    target_value DOUBLE PRECISION NOT NULL CHECK (target_value > 0),
    starts_on DATE NOT NULL,
    ends_on DATE NOT NULL,
    active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (ends_on >= starts_on)
);

CREATE INDEX goals_user_active_idx ON goals (user_id, active, created_at DESC);

ALTER TABLE activity_photos ADD COLUMN storage_key TEXT;

CREATE INDEX activity_photos_activity_idx ON activity_photos (activity_id, created_at DESC);

CREATE INDEX notifications_unread_idx
ON notifications (user_id, created_at DESC)
WHERE read_at IS NULL;
