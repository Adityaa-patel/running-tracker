<script lang="ts">
  import { page } from '$app/stores';
  import { api } from '$lib/api';
  import { session } from '$lib/auth';
  import { formatDate, formatKilometres, formatDuration, formatPace, formatSpeed } from '$lib/format';
  import type { LeaderboardEntry, Segment } from '$lib/types';
  import MapCanvas from '$lib/components/MapCanvas.svelte';
  import { drawEndpoint, drawRoute, fitRoute } from '$lib/mapHelpers';

  let segment: Segment | null = null;
  let entries: LeaderboardEntry[] = [];
  let effortCount = 0;
  let loading = true;
  let error = '';
  let filter: 'all' | 'following' | 'year' = 'all';
  let map: any = null;
  let mapReady = false;
  let coords: [number, number][] = [];
  let loadedId = '';

  $: currentId = $page.params.id ?? '';
  $: if (currentId && currentId !== loadedId) void load();

  async function load() {
    if (!currentId) return;
    loadedId = currentId;
    loading = true;
    error = '';
    try {
      const detail = await api.segment(currentId);
      segment = detail.segment;
      entries = detail.leaderboard;
      effortCount = detail.effort_count;
      coords = JSON.parse(segment.geojson).coordinates as [number, number][];
      renderMap();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  async function changeFilter(next: typeof filter) {
    filter = next;
    if (!segment) return;
    try {
      const response = await api.leaderboard(segment.id, next);
      entries = response.entries;
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  function renderMap() {
    if (!map || !mapReady || coords.length < 2) return;
    drawRoute(map, 'segment-route', coords, {
      color: '#d9381e',
      width: 5,
      casing: false
    });
    drawEndpoint(map, 'seg-start', coords[0][0], coords[0][1], '#2f6b48');
    drawEndpoint(map, 'seg-end', coords[coords.length - 1][0], coords[coords.length - 1][1], '#d9381e');
    fitRoute(map, coords, 100);
    map.easeTo({ pitch: 48, duration: 0 });
  }

  $: paceUnit = segment?.sport_type === 'ride' || segment?.sport_type === 'gravel_ride' || segment?.sport_type === 'mtb';
</script>

<svelte:head>
  <title>{segment ? `${segment.name} / Veloce` : 'Veloce / Segment'}</title>
</svelte:head>

{#if loading}
  <div class="empty"><span class="spinner"></span> Loading segment…</div>
{:else if error && !segment}
  <div class="empty"><p>{error}</p><a class="btn" href="/explore">Back to explorer</a></div>
{:else if segment}
  <div class="page-head">
    <div>
      <div class="eyebrow eyebrow-accent">
        {segment.sport_type.replace('_', ' ')} · {segment.climb_category === 5 ? 'Hors catégorie' : segment.climb_category ? `Cat ${segment.climb_category}` : 'Flat'}
      </div>
      <h1>{segment.name}</h1>
      <p>
        {formatKilometres(segment.distance_meters)} km · {Math.round(segment.elevation_gain_meters)} m gain ·
        {segment.avg_grade_percent.toFixed(1)}% average grade · {effortCount} efforts
      </p>
    </div>
    <div class="toolbar">
      <a class="btn" href="/explore">Explore map</a>
    </div>
  </div>

  <div class="segment-layout">
    <section class="map-frame">
      <MapCanvas
        center={coords[0] ?? [6.8694, 45.9237]}
        zoom={13}
        pitch={48}
        heightClass="map-tall"
        onready={(instance) => {
          map = instance;
          mapReady = true;
          renderMap();
        }}
      />
      <div class="map-overlay tl">
        <div class="map-legend"><span class="trophy">◆</span> KOM {entries[0]?.username ?? '—'}</div>
      </div>
    </section>

    <aside class="panel">
      <div class="panel-head">
        <span class="eyebrow">Leaderboard</span>
        <div class="toolbar">
          <button class="btn btn-ghost" class:btn-primary={filter === 'all'} on:click={() => changeFilter('all')}>All</button>
          {#if $session}
            <button class="btn btn-ghost" class:btn-primary={filter === 'following'} on:click={() => changeFilter('following')}>Following</button>
          {/if}
          <button class="btn btn-ghost" class:btn-primary={filter === 'year'} on:click={() => changeFilter('year')}>Year</button>
        </div>
      </div>

      {#if entries.length === 0}
        <div class="panel-body tiny">No efforts on this segment yet.</div>
      {:else}
        <table class="table">
          <thead>
            <tr>
              <th>#</th>
              <th>Athlete</th>
              <th>Time</th>
              <th>{paceUnit ? 'km/h' : 'pace'}</th>
            </tr>
          </thead>
          <tbody>
            {#each entries as entry}
              <tr class:kom={entry.is_kom}>
                <td class="mono">
                  {entry.rank}
                  {#if entry.is_kom}<span class="trophy" title="KOM">◆</span>{/if}
                </td>
                <td>
                  <a href={`/athletes/${entry.username}`}>{entry.display_name}</a>
                  <div class="tiny mono">{formatDate(entry.achieved_at)}</div>
                </td>
                <td class="mono">{formatDuration(entry.elapsed_seconds)}</td>
                <td class="mono">
                  {paceUnit ? formatSpeed(segment.distance_meters / entry.elapsed_seconds) : formatPace(segment.distance_meters / entry.elapsed_seconds)}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </aside>
  </div>

  <div class="grid grid-3 notes">
    <div class="panel panel-body">
      <div class="eyebrow">Match rule</div>
      <p class="tiny">Start and finish must be within 20 m of the activity, and 92% of the matched line must sit inside a 20 m buffer of the segment.</p>
    </div>
    <div class="panel panel-body">
      <div class="eyebrow">Direction</div>
      <p class="tiny">The projected start fraction must be lower than the end fraction. Reverse passes never produce an effort.</p>
    </div>
    <div class="panel panel-body">
      <div class="eyebrow">Ranking</div>
      <p class="tiny">Redis keeps the best time per athlete in a sorted set. Personal bests are recalculated from Postgres after every effort.</p>
    </div>
  </div>

  {#if error}
    <div class="empty error-box"><p>{error}</p></div>
  {/if}
{/if}

<style>
  .segment-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 440px;
    gap: 14px;
    align-items: start;
    margin-bottom: 14px;
  }

  .segment-layout .panel {
    max-height: 680px;
    overflow: auto;
  }

  .kom {
    background: var(--accent-soft);
  }

  .trophy {
    color: var(--warning);
    margin-left: 4px;
  }

  .notes p {
    margin-top: 5px;
  }

  .error-box {
    margin-top: 14px;
    border-color: var(--accent);
    color: var(--accent);
  }

  @media (max-width: 1000px) {
    .segment-layout {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
