-- Veloce uses PostGIS for geometry. TimescaleDB is optional locally; the Docker
-- image enables it, while a plain PostgreSQL install still runs the schema.
CREATE EXTENSION IF NOT EXISTS postgis;
CREATE EXTENSION IF NOT EXISTS pgcrypto;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_available_extensions WHERE name = 'timescaledb') THEN
        EXECUTE 'CREATE EXTENSION IF NOT EXISTS timescaledb';
    END IF;
END
$$;

-- Keep spatial reference metadata predictable across fresh databases.
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM spatial_ref_sys WHERE srid = 4326) THEN
        RAISE EXCEPTION 'PostGIS install is missing SRID 4326';
    END IF;
END
$$;
