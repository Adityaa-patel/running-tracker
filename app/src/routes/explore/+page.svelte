<script lang="ts">
  import { api } from '$lib/api';
  import { formatKilometres } from '$lib/format';
  import type { Segment, Sport } from '$lib/types';
  import MapCanvas from '$lib/components/MapCanvas.svelte';
  import { accentColor, drawLineFeatures, fitRoute } from '$lib/mapHelpers';
  import { theme } from '$lib/theme';

  let map: any = null;
  let mapReady = false;
  let segments: Segment[] = [];
  let selected: Segment | null = null;
  let sport = 'all';
  let loading = false;
  let error = '';

  const sports: (Sport | 'all')[] = [
    'all',
    'run',
    'trail_run',
    'ride',
    'gravel_ride',
    'mtb',
    'hike',
    'walk'
  ];

  function ready(instance: any) {
    map = instance;
    mapReady = true;
    const bounds = map.getBounds();
    void searchBounds(bounds);
    map.on('click', (event: any) => {
      if (!map.getLayer('segments-line')) return;
      const features = map.queryRenderedFeatures(event.point, { layers: ['segments-line'] });
      const id = features?.[0]?.properties?.id;
      const found = segments.find((segment) => segment.id === id);
      if (found) choose(found);
    });
    map.on('mousemove', (event: any) => {
      if (!map.getLayer('segments-line')) return;
      const features = map.queryRenderedFeatures(event.point, { layers: ['segments-line'] });
      map.getCanvas().style.cursor = features.length ? 'pointer' : '';
    });
  }

  async function search() {
    if (!mapReady || !map) return;
    await searchBounds(map.getBounds());
  }

  async function searchBounds(bounds: any) {
    loading = true;
    error = '';
    try {
      segments = await api.exploreSegments({
        minLng: bounds.getWest(),
        minLat: bounds.getSouth(),
        maxLng: bounds.getEast(),
        maxLat: bounds.getNorth(),
        sport: sport === 'all' ? undefined : sport
      });
      drawSegments();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  function drawSegments() {
    if (!map || !map.isStyleLoaded()) return;
    const features = segments.map((segment) => {
      const geometry = JSON.parse(segment.geojson);
      return {
        type: 'Feature',
        properties: { id: segment.id, name: segment.name, sport: segment.sport_type },
        geometry
      };
    });
    drawLineFeatures(map, 'segments', features as any, accentColor($theme), 3.5);
  }

  function choose(segment: Segment) {
    selected = segment;
    if (!map) return;
    const geometry = JSON.parse(segment.geojson);
    const coords = (geometry.coordinates ?? []) as [number, number][];
    if (coords.length > 1) fitRoute(map, coords, 110);
  }

  function onSportChange() {
    void search();
  }
</script>

<svelte:head>
  <title>Veloce / Segments</title>
</svelte:head>

<div class="page-head">
  <div>
    <div class="eyebrow eyebrow-accent">Spatial search</div>
    <h1>Find the climb.</h1>
    <p>
      Segments are stored as PostGIS lines. Candidate matching happens after an activity
      is processed, with endpoint checks and a 92% line-coverage test to reject parallel roads.
    </p>
  </div>
  <div class="toolbar">
    <select class="select" bind:value={sport} on:change={onSportChange} aria-label="Sport filter">
      {#each sports as item}
        <option value={item}>{item === 'all' ? 'All sports' : item.replace('_', ' ')}</option>
      {/each}
    </select>
    <button class="btn" on:click={search} disabled={loading}>{loading ? 'Searching' : 'Search this map'}</button>
  </div>
</div>

<div class="explore">
  <section class="map-frame">
    <MapCanvas
      center={[6.8694, 45.9237]}
      zoom={10}
      pitch={42}
      heightClass="map-full"
      onready={ready}
    />
    <div class="map-overlay tl">
      <div class="map-legend"><span class="dot"></span> {segments.length} segments in view</div>
    </div>
  </section>

  <aside class="panel">
    <div class="panel-head">
      <span class="eyebrow">Results</span>
      <span class="mono tiny">{segments.length}</span>
    </div>
    {#if error}
      <div class="panel-body error">{error}</div>
    {:else if segments.length === 0}
      <div class="panel-body tiny">No segments in this view. Pan the map and search again.</div>
    {:else}
      <div class="results">
        {#each segments as segment (segment.id)}
          <button class="result" class:selected={selected?.id === segment.id} on:click={() => choose(segment)}>
            <span class="result-name">{segment.name}</span>
            <span class="tiny mono">
              {formatKilometres(segment.distance_meters)} km · {Math.round(segment.elevation_gain_meters)} m ·
              {segment.avg_grade_percent.toFixed(1)}%
            </span>
            <span class="tag">{segment.sport_type.replace('_', ' ')}</span>
          </button>
        {/each}
      </div>
    {/if}
    {#if selected}
      <div class="selected panel-body">
        <div class="eyebrow">Selected</div>
        <h3>{selected.name}</h3>
        <div class="stat-grid">
          <div class="stat">
            <div class="eyebrow">Distance</div>
            <div class="metric-value">{formatKilometres(selected.distance_meters)}<small>km</small></div>
          </div>
          <div class="stat">
            <div class="eyebrow">Grade</div>
            <div class="metric-value">{selected.avg_grade_percent.toFixed(1)}<small>%</small></div>
          </div>
          <div class="stat">
            <div class="eyebrow">Gain</div>
            <div class="metric-value">{Math.round(selected.elevation_gain_meters)}<small>m</small></div>
          </div>
          <div class="stat">
            <div class="eyebrow">Category</div>
            <div class="metric-value">{selected.climb_category === 5 ? 'HC' : selected.climb_category || '—'}</div>
          </div>
        </div>
        <a class="btn" href={`/segments/${selected.id}`}>Open leaderboard</a>
      </div>
    {/if}
  </aside>
</div>

<style>
  .explore {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 360px;
    gap: 14px;
    align-items: start;
  }

  .map-frame {
    min-width: 0;
  }

  .results {
    max-height: 440px;
    overflow: auto;
  }

  .result {
    display: grid;
    gap: 3px;
    width: 100%;
    padding: 11px 13px;
    background: transparent;
    border: 0;
    border-bottom: 1px solid var(--border);
    text-align: left;
  }

  .result:last-child {
    border-bottom: 0;
  }

  .result:hover,
  .result.selected {
    background: var(--accent-soft);
  }

  .result-name {
    font-size: 13px;
    font-weight: 600;
  }

  .result .tag {
    justify-self: start;
    margin-top: 2px;
  }

  .selected {
    border-top: 1px solid var(--border);
    display: grid;
    gap: 10px;
  }

  .selected .stat-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .selected .stat {
    min-height: 66px;
    padding: 8px 10px;
  }

  .selected .metric-value {
    font-size: 20px;
  }

  .error {
    color: var(--accent);
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
    display: inline-block;
  }

  @media (max-width: 980px) {
    .explore {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
