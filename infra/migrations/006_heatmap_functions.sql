-- Public heatmap. Martin exposes this function directly, so it must never read
-- a caller-supplied user id or a non-public activity.
CREATE OR REPLACE FUNCTION get_heatmap_tiles(
    z integer,
    x integer,
    y integer,
    query_params jsonb DEFAULT '{}'::jsonb
)
RETURNS bytea
LANGUAGE plpgsql
STABLE
PARALLEL SAFE
AS $$
DECLARE
    tile_bounds geometry := ST_TileEnvelope(z, x, y);
    simplify_m double precision;
    tile bytea;
BEGIN
    IF z < 0 OR z > 22 THEN
        RETURN ''::bytea;
    END IF;

    simplify_m := CASE
        WHEN z <= 6 THEN 140
        WHEN z <= 9 THEN 55
        WHEN z <= 12 THEN 16
        WHEN z <= 14 THEN 5
        ELSE 1.5
    END;

    WITH source AS (
        SELECT ST_SimplifyPreserveTopology(
                   ST_Transform(a.public_route_geom, 3857),
                   simplify_m
               ) AS geom
        FROM activities a
        WHERE a.public_route_geom IS NOT NULL
          AND a.visibility = 'public'
          AND (query_params->>'sport_type' IS NULL
               OR a.sport_type = query_params->>'sport_type')
          AND a.public_route_geom && ST_Transform(tile_bounds, 4326)
    ),
    clipped AS (
        SELECT ST_AsMVTGeom(geom, tile_bounds, 4096, 256, true) AS geom
        FROM source
        WHERE geom IS NOT NULL
    )
    SELECT ST_AsMVT(clipped, 'heatmap', 4096, 'geom')
    INTO tile
    FROM clipped;

    RETURN coalesce(tile, ''::bytea);
END;
$$;

COMMENT ON FUNCTION get_heatmap_tiles(integer, integer, integer, jsonb)
IS 'Zoom adaptive MVT source for the public activity heatmap.';

-- Personal heatmap. Not registered with Martin. The API checks the JWT first and
-- passes the authenticated user id, so private routes never appear in a public
-- tile request.
CREATE OR REPLACE FUNCTION get_personal_heatmap_tiles(
    z integer,
    x integer,
    y integer,
    p_user_id uuid,
    p_sport_type text DEFAULT NULL
)
RETURNS bytea
LANGUAGE plpgsql
STABLE
PARALLEL SAFE
AS $$
DECLARE
    tile_bounds geometry := ST_TileEnvelope(z, x, y);
    simplify_m double precision;
    tile bytea;
BEGIN
    IF z < 0 OR z > 22 THEN
        RETURN ''::bytea;
    END IF;

    simplify_m := CASE
        WHEN z <= 6 THEN 140
        WHEN z <= 9 THEN 55
        WHEN z <= 12 THEN 16
        WHEN z <= 14 THEN 5
        ELSE 1.5
    END;

    WITH source AS (
        SELECT ST_SimplifyPreserveTopology(
                   ST_Transform(a.public_route_geom, 3857),
                   simplify_m
               ) AS geom
        FROM activities a
        WHERE a.public_route_geom IS NOT NULL
          AND a.user_id = p_user_id
          AND (p_sport_type IS NULL OR a.sport_type = p_sport_type)
          AND a.public_route_geom && ST_Transform(tile_bounds, 4326)
    ),
    clipped AS (
        SELECT ST_AsMVTGeom(geom, tile_bounds, 4096, 256, true) AS geom
        FROM source
        WHERE geom IS NOT NULL
    )
    SELECT ST_AsMVT(clipped, 'heatmap', 4096, 'geom')
    INTO tile
    FROM clipped;

    RETURN coalesce(tile, ''::bytea);
END;
$$;

COMMENT ON FUNCTION get_personal_heatmap_tiles(integer, integer, integer, uuid, text)
IS 'Authenticated MVT source for one athlete heatmap.';

-- Segment matching starts with a cheap bounding box pass. These two indexes
-- keep that pass on the index even when the table grows past a few million rows.
CREATE INDEX IF NOT EXISTS activities_sport_public_geom_idx
ON activities (sport_type)
WHERE public_route_geom IS NOT NULL;
