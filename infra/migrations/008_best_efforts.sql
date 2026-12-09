CREATE TABLE activity_best_efforts (
    activity_id UUID NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    distance_meters DOUBLE PRECISION NOT NULL CHECK (distance_meters > 0),
    elapsed_seconds DOUBLE PRECISION NOT NULL CHECK (elapsed_seconds > 0),
    achieved_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (activity_id, distance_meters)
);

CREATE INDEX activity_best_efforts_user_idx
ON activity_best_efforts (user_id, distance_meters, elapsed_seconds ASC);
