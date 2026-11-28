CREATE OR REPLACE FUNCTION set_updated_at()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$;

CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    username VARCHAR(32) UNIQUE NOT NULL
        CHECK (username ~ '^[a-z0-9_]{3,32}$'),
    email VARCHAR(255) UNIQUE NOT NULL,
    password_hash TEXT NOT NULL,
    display_name VARCHAR(80) NOT NULL,
    bio TEXT,
    avatar_url TEXT,
    city VARCHAR(80),
    country VARCHAR(80),
    weight_kg NUMERIC(5,2) CHECK (weight_kg IS NULL OR (weight_kg > 20 AND weight_kg < 400)),
    ftp_watts INT CHECK (ftp_watts IS NULL OR (ftp_watts >= 0 AND ftp_watts <= 2500)),
    max_hr INT CHECK (max_hr IS NULL OR (max_hr >= 60 AND max_hr <= 260)),
    resting_hr INT CHECK (resting_hr IS NULL OR (resting_hr >= 25 AND resting_hr <= 140)),
    privacy_default VARCHAR(16) NOT NULL DEFAULT 'public'
        CHECK (privacy_default IN ('public', 'followers', 'private')),
    privacy_zone_center GEOGRAPHY(Point, 4326),
    privacy_zone_radius_m INT NOT NULL DEFAULT 250
        CHECK (privacy_zone_radius_m BETWEEN 100 AND 1000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TRIGGER users_touch_updated_at
BEFORE UPDATE ON users
FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE INDEX users_created_at_idx ON users (created_at DESC);

CREATE TABLE gear (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name VARCHAR(100) NOT NULL,
    brand VARCHAR(60),
    model VARCHAR(60),
    gear_type VARCHAR(16) NOT NULL CHECK (gear_type IN ('shoes', 'bike')),
    max_distance_m DOUBLE PRECISION CHECK (max_distance_m IS NULL OR max_distance_m > 0),
    total_distance_m DOUBLE PRECISION NOT NULL DEFAULT 0 CHECK (total_distance_m >= 0),
    is_default BOOLEAN NOT NULL DEFAULT FALSE,
    retired BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TRIGGER gear_touch_updated_at
BEFORE UPDATE ON gear
FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE UNIQUE INDEX gear_one_default_per_type
ON gear (user_id, gear_type)
WHERE is_default AND NOT retired;

CREATE INDEX gear_user_idx ON gear (user_id, retired);

CREATE TABLE follows (
    follower_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    following_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    status VARCHAR(12) NOT NULL DEFAULT 'accepted'
        CHECK (status IN ('accepted', 'pending')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (follower_id, following_id),
    CHECK (follower_id <> following_id)
);

CREATE INDEX follows_following_idx ON follows (following_id, status);

CREATE TABLE refresh_tokens (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT UNIQUE NOT NULL,
    user_agent TEXT,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at TIMESTAMPTZ
);

CREATE INDEX refresh_tokens_user_idx ON refresh_tokens (user_id)
WHERE revoked_at IS NULL;
