<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import * as maplibregl from 'maplibre-gl';
  import { mapStyle } from '$lib/mapStyle';
  import { theme } from '$lib/theme';

  export let center: [number, number] = [6.8694, 45.9237];
  export let zoom = 11;
  export let pitch = 0;
  export let bearing = 0;
  export let interactive = true;
  export let heightClass = 'map-tall';
  export let onready: (map: maplibregl.Map) => void = () => {};

  let container: HTMLDivElement;
  let map: maplibregl.Map | null = null;
  let ready = false;
  let unsubscribe: (() => void) | null = null;

  onMount(() => {
    map = new maplibregl.Map({
      container,
      style: mapStyle($theme),
      center,
      zoom,
      pitch,
      bearing,
      interactive,
      attributionControl: false,
      maxPitch: 82
    });

    map.addControl(new maplibregl.NavigationControl({ showCompass: true }), 'top-right');
    map.addControl(new maplibregl.ScaleControl({ unit: 'metric', maxWidth: 110 }), 'bottom-left');
    map.addControl(new maplibregl.AttributionControl({ compact: true }), 'bottom-right');
    map.dragRotate.enable();
    map.touchZoomRotate.enableRotation();

    map.on('load', () => {
      ready = true;
      onready(map!);
    });

    unsubscribe = theme.subscribe((value) => {
      if (!map || !ready) return;
      map.setStyle(mapStyle(value), { diff: false });
      map.once('styledata', () => onready(map!));
    });

    return () => {
      unsubscribe?.();
      map?.remove();
      map = null;
    };
  });

  onDestroy(() => {
    unsubscribe?.();
  });

  export function getMap() {
    return map;
  }
</script>

<div bind:this={container} class="map-frame {heightClass}" role="region" aria-label="Interactive route map"></div>
