import type { Map } from 'maplibre-gl';
import type { Theme } from './theme';
import { API_BASE, MARTIN_BASE, getAccessToken } from './api';

export const ACCENT = { light: '#d9381e', dark: '#e05a2b' };

export function accentColor(theme: Theme): string {
  return theme === 'dark' ? ACCENT.dark : ACCENT.light;
}

function removeLayerAndSource(map: Map, id: string) {
  if (map.getLayer(`${id}-casing`)) map.removeLayer(`${id}-casing`);
  if (map.getLayer(`${id}-line`)) map.removeLayer(`${id}-line`);
  if (map.getLayer(id)) map.removeLayer(id);
  if (map.getSource(id)) map.removeSource(id);
}

export function drawRoute(
  map: Map,
  id: string,
  coordinates: [number, number][],
  options: {
    color?: string;
    width?: number;
    gradient?: [number, string][];
    casing?: boolean;
  } = {}
) {
  if (coordinates.length < 2 || !map.isStyleLoaded()) return;
  removeLayerAndSource(map, id);

  const color = options.color ?? '#d9381e';
  map.addSource(id, {
    type: 'geojson',
    lineMetrics: Boolean(options.gradient),
    data: {
      type: 'Feature',
      properties: {},
      geometry: { type: 'LineString', coordinates }
    }
  });

  if (options.casing !== false) {
    map.addLayer({
      id: `${id}-casing`,
      type: 'line',
      source: id,
      layout: { 'line-join': 'round', 'line-cap': 'round' },
      paint: {
        'line-color': 'rgba(0,0,0,0.28)',
        'line-width': (options.width ?? 4) + 2.2
      }
    });
  }

  const paint: any = {
    'line-width': options.width ?? 4,
    'line-opacity': 0.98
  };
  if (options.gradient && options.gradient.length > 1) {
    paint['line-gradient'] = [
      'interpolate',
      ['linear'],
      ['line-progress'],
      ...options.gradient.flatMap(([progress, stopColor]) => [progress, stopColor])
    ];
  } else {
    paint['line-color'] = color;
  }

  map.addLayer({
    id: `${id}-line`,
    type: 'line',
    source: id,
    layout: { 'line-join': 'round', 'line-cap': 'round' },
    paint
  });
}

export function drawLineFeatures(
  map: Map,
  id: string,
  features: GeoJSON.Feature[],
  color: string,
  width = 3
) {
  if (!map.isStyleLoaded()) return;
  removeLayerAndSource(map, id);
  map.addSource(id, {
    type: 'geojson',
    data: { type: 'FeatureCollection', features }
  });
  map.addLayer({
    id: `${id}-line`,
    type: 'line',
    source: id,
    layout: { 'line-join': 'round', 'line-cap': 'round' },
    paint: {
      'line-color': color,
      'line-width': width,
      'line-opacity': 0.95
    }
  });
}

export function drawEndpoint(
  map: Map,
  id: string,
  lng: number,
  lat: number,
  color: string
) {
  if (!map.isStyleLoaded()) return;
  if (map.getLayer(`${id}-circle`)) map.removeLayer(`${id}-circle`);
  if (map.getSource(id)) map.removeSource(id);

  map.addSource(id, {
    type: 'geojson',
    data: {
      type: 'Feature',
      properties: {},
      geometry: { type: 'Point', coordinates: [lng, lat] }
    }
  });
  map.addLayer({
    id: `${id}-circle`,
    type: 'circle',
    source: id,
    paint: {
      'circle-radius': 6,
      'circle-color': color,
      'circle-stroke-color': '#ffffff',
      'circle-stroke-width': 2
    }
  });
}

export function updateRouteCoordinates(
  map: Map,
  id: string,
  coordinates: [number, number][]
) {
  const source = map.getSource(id) as any;
  if (!source) {
    drawRoute(map, id, coordinates);
    return;
  }
  source.setData({
    type: 'Feature',
    properties: {},
    geometry: { type: 'LineString', coordinates }
  });
}

export function fitRoute(map: Map, coordinates: [number, number][], padding = 56) {
  if (coordinates.length === 0) return;
  let minLng = coordinates[0][0];
  let maxLng = coordinates[0][0];
  let minLat = coordinates[0][1];
  let maxLat = coordinates[0][1];
  for (const [lng, lat] of coordinates) {
    minLng = Math.min(minLng, lng);
    maxLng = Math.max(maxLng, lng);
    minLat = Math.min(minLat, lat);
    maxLat = Math.max(maxLat, lat);
  }
  if (minLng === maxLng && minLat === maxLat) {
    map.easeTo({ center: [minLng, minLat], zoom: 14 });
    return;
  }
  map.fitBounds(
    [
      [minLng, minLat],
      [maxLng, maxLat]
    ],
    { padding, duration: 700 }
  );
}

export function addHeatmapSource(
  map: Map,
  id: string,
  sportType: string,
  theme: Theme,
  userId?: string
) {
  if (!map.isStyleLoaded()) return;
  if (map.getLayer(`${id}-line`)) map.removeLayer(`${id}-line`);
  if (map.getSource(id)) map.removeSource(id);

  const params = new URLSearchParams();
  if (sportType && sportType !== 'all') params.set('sport_type', sportType);

  let tiles: string;
  if (userId) {
    params.set('token', getAccessToken() ?? '');
    tiles = `${API_BASE}/api/v1/heatmap/{z}/{x}/{y}?${params.toString()}`;
  } else {
    tiles = `${MARTIN_BASE}/get_heatmap_tiles/{z}/{x}/{y}${params.toString() ? `?${params.toString()}` : ''}`;
  }

  map.addSource(id, {
    type: 'vector',
    tiles: [tiles],
    minzoom: 0,
    maxzoom: 16
  });
  map.addLayer({
    id: `${id}-line`,
    type: 'line',
    source: id,
    'source-layer': 'heatmap',
    paint: {
      'line-color': theme === 'dark' ? '#e05a2b' : '#d9381e',
      'line-width': ['interpolate', ['linear'], ['zoom'], 6, 1.2, 10, 2.2, 14, 4.2, 16, 5],
      'line-opacity': 0.18
    }
  });
}

export function boundsOf(coordinates: [number, number][]): {
  minLng: number;
  minLat: number;
  maxLng: number;
  maxLat: number;
} {
  let minLng = coordinates[0]?.[0] ?? 0;
  let maxLng = minLng;
  let minLat = coordinates[0]?.[1] ?? 0;
  let maxLat = minLat;
  for (const [lng, lat] of coordinates) {
    minLng = Math.min(minLng, lng);
    maxLng = Math.max(maxLng, lng);
    minLat = Math.min(minLat, lat);
    maxLat = Math.max(maxLat, lat);
  }
  return { minLng, minLat, maxLng, maxLat };
}
