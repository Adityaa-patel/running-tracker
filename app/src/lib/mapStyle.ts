import type { Theme } from './theme';

interface Palette {
  canvas: string;
  water: string;
  land: string;
  park: string;
  contour: string;
  ink: string;
  secondary: string;
  road: string;
  roadCasing: string;
}

const light: Palette = {
  canvas: '#e8e5dc',
  water: '#d7d6cf',
  land: '#ece9df',
  park: '#e2e0d5',
  contour: '#c9c5b8',
  ink: '#161614',
  secondary: '#64635e',
  road: '#f4f3ef',
  roadCasing: '#cfcbc0'
};

const dark: Palette = {
  canvas: '#141613',
  water: '#1b1e1b',
  land: '#171916',
  park: '#1c1f1b',
  contour: '#232621',
  ink: '#ecebe6',
  secondary: '#8a8982',
  road: '#222520',
  roadCasing: '#2c302a'
};

export function mapStyle(theme: Theme): any {
  const p = theme === 'dark' ? dark : light;

  return {
    version: 8,
    name: 'Veloce Topographic',
    glyphs: 'https://tiles.openfreemap.org/fonts/{fontstack}/{range}.pbf',
    sources: {
      base: {
        type: 'vector',
        url: 'https://tiles.openfreemap.org/planet',
        attribution: 'OpenFreeMap | OpenStreetMap'
      },
      terrain: {
        type: 'raster-dem',
        url: 'https://demotiles.maplibre.org/terrain-tiles/tiles.json',
        tileSize: 256,
        maxzoom: 14,
        attribution: 'MapLibre terrain tiles'
      }
    },
    terrain: {
      source: 'terrain',
      exaggeration: 1.25
    },
    layers: [
      {
        id: 'background',
        type: 'background',
        paint: { 'background-color': p.canvas }
      },
      {
        id: 'land',
        type: 'fill',
        source: 'base',
        'source-layer': 'landcover',
        paint: { 'fill-color': p.land, 'fill-opacity': 0.55 }
      },
      {
        id: 'parks',
        type: 'fill',
        source: 'base',
        'source-layer': 'landuse',
        filter: ['in', 'class', 'park', 'wood', 'grass', 'scrub', 'forest'],
        paint: { 'fill-color': p.park, 'fill-opacity': 0.7 }
      },
      {
        id: 'water',
        type: 'fill',
        source: 'base',
        'source-layer': 'water',
        paint: { 'fill-color': p.water, 'fill-opacity': 0.95 }
      },
      {
        id: 'waterways',
        type: 'line',
        source: 'base',
        'source-layer': 'waterway',
        paint: {
          'line-color': p.water,
          'line-width': ['interpolate', ['linear'], ['zoom'], 8, 0.6, 15, 2]
        }
      },
      {
        id: 'hillshade',
        type: 'hillshade',
        source: 'terrain',
        paint: {
          'hillshade-shadow-color': theme === 'dark' ? '#050605' : '#9f9b8d',
          'hillshade-highlight-color': theme === 'dark' ? '#2a2d28' : '#ffffff',
          'hillshade-accent-color': p.contour,
          'hillshade-opacity': theme === 'dark' ? 0.42 : 0.25
        }
      },
      {
        id: 'boundaries',
        type: 'line',
        source: 'base',
        'source-layer': 'boundary',
        filter: ['<=', ['get', 'admin_level'], 4],
        paint: {
          'line-color': p.contour,
          'line-width': 0.8,
          'line-dasharray': [3, 2]
        }
      },
      {
        id: 'road-casing',
        type: 'line',
        source: 'base',
        'source-layer': 'transportation',
        filter: [
          'in',
          'class',
          'motorway',
          'trunk',
          'primary',
          'secondary',
          'tertiary',
          'minor',
          'service'
        ],
        paint: {
          'line-color': p.roadCasing,
          'line-width': ['interpolate', ['linear'], ['zoom'], 8, 1, 12, 2.6, 16, 7],
          'line-opacity': 0.9
        }
      },
      {
        id: 'roads',
        type: 'line',
        source: 'base',
        'source-layer': 'transportation',
        filter: [
          'in',
          'class',
          'motorway',
          'trunk',
          'primary',
          'secondary',
          'tertiary',
          'minor',
          'service'
        ],
        paint: {
          'line-color': p.road,
          'line-width': ['interpolate', ['linear'], ['zoom'], 8, 0.4, 12, 1.3, 16, 4.4]
        }
      },
      {
        id: 'buildings',
        type: 'fill',
        source: 'base',
        'source-layer': 'building',
        minzoom: 14,
        paint: { 'fill-color': p.contour, 'fill-opacity': 0.28 }
      },
      {
        id: 'place-labels',
        type: 'symbol',
        source: 'base',
        'source-layer': 'place',
        filter: ['in', 'class', 'city', 'town', 'village', 'suburb'],
        layout: {
          'text-field': ['coalesce', ['get', 'name:latin'], ['get', 'name']],
          'text-font': ['Noto Sans Regular'],
          'text-size': ['interpolate', ['linear'], ['zoom'], 6, 10, 12, 13, 16, 15],
          'text-letter-spacing': 0.08,
          'text-transform': 'uppercase'
        },
        paint: {
          'text-color': p.secondary,
          'text-halo-color': p.canvas,
          'text-halo-width': 1.2
        }
      }
    ]
  };
}
