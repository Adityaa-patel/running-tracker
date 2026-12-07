<script lang="ts">
  import { session } from '$lib/auth';
  import MapCanvas from '$lib/components/MapCanvas.svelte';
  import { addHeatmapSource } from '$lib/mapHelpers';
  import { theme } from '$lib/theme';
  import type { Sport } from '$lib/types';

  let map: any = null;
  let mapReady = false;
  let sport = 'all';
  let personal = false;
  let error = '';

  const sports: (Sport | 'all')[] = ['all', 'run', 'trail_run', 'ride', 'gravel_ride', 'mtb', 'hike', 'walk'];

  function ready(instance: any) {
    map = instance;
    mapReady = true;
    render();
  }

  function render() {
    if (!map || !mapReady) return;
    try {
      addHeatmapSource(map, 'heat', sport, $theme, personal && $session ? $session.user.id : undefined);
    } catch (err) {
      error = String(err);
    }
  }

  $: if (mapReady) render();
</script>

<svelte:head>
  <title>Veloce / Heatmap</title>
</svelte:head>

<div class="page-head">
  <div>
    <div class="eyebrow eyebrow-accent">Vector tiles</div>
    <h1>Where the miles land.</h1>
    <p>
      A PostGIS function clips each route to the tile envelope, simplifies by zoom, and packs
      it as MVT. Martin serves the tiles without an application round trip.
    </p>
  </div>
  <div class="toolbar">
    <select class="select" bind:value={sport} on:change={render} aria-label="Sport filter">
      {#each sports as item}
        <option value={item}>{item === 'all' ? 'All sports' : item.replace('_', ' ')}</option>
      {/each}
    </select>
    <label class="switch">
      <input type="checkbox" bind:checked={personal} on:change={render} disabled={!$session} />
      <span class="mono">My heatmap</span>
    </label>
  </div>
</div>

<div class="map-frame">
  <MapCanvas
    center={[6.8694, 45.9237]}
    zoom={9}
    pitch={38}
    heightClass="map-full"
    onready={ready}
  />
  <div class="map-overlay tl">
    <div class="map-legend">
      <span class="heat-key"></span>
      {personal ? 'Personal traces' : 'Public traces'} · {sport === 'all' ? 'all sports' : sport}
    </div>
  </div>
  <div class="map-overlay tr note">
    <span class="eyebrow">Source</span>
    <span class="mono tiny">get_heatmap_tiles(z,x,y)</span>
  </div>
  {#if error}
    <div class="map-overlay bl error">{error}</div>
  {/if}
</div>

<div class="grid grid-3 notes">
  <div class="panel panel-body">
    <div class="eyebrow">Zoom adaptive</div>
    <p class="tiny">Simplification tolerance drops as z increases, from 140 m at z6 to 1.5 m at z15.</p>
  </div>
  <div class="panel panel-body">
    <div class="eyebrow">Privacy first</div>
    <p class="tiny">Tiles read <span class="mono">public_route_geom</span>, which already has the start and end of each activity clipped.</p>
  </div>
  <div class="panel panel-body">
    <div class="eyebrow">Cache</div>
    <p class="tiny">Martin keeps decoded tiles in memory. Ingest publishes a heatmap invalidation event on Redis.</p>
  </div>
</div>

<style>
  .map-frame {
    margin-bottom: 14px;
  }

  .heat-key {
    display: inline-block;
    width: 26px;
    height: 3px;
    background: var(--accent);
    opacity: 0.55;
  }

  .switch {
    display: flex;
    align-items: center;
    gap: 7px;
  }

  .switch input {
    accent-color: var(--accent);
  }

  .switch span {
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--ink-secondary);
  }

  .note {
    display: grid;
    gap: 2px;
  }

  .notes p {
    margin-top: 5px;
    line-height: 1.45;
  }

  .error {
    color: var(--accent);
  }
</style>
