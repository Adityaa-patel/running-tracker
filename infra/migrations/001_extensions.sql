-- Veloce runs on PostGIS for geometry and TimescaleDB for the telemetry stream.
CREATE EXTENSION IF NOT EXISTS postgis;
CREATE EXTENSION IF NOT EXISTS timescaledb;
CREATE EXTENSION IF NOT EXISTS pgcrypto;

-- Keep spatial reference metadata predictable across fresh databases.
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM spatial_ref_sys WHERE srid = 4326) THEN
        RAISE EXCEPTION 'PostGIS install is missing SRID 4326';
    END IF;
END
$$;
