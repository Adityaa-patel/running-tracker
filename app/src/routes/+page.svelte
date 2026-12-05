<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import { session } from '$lib/auth';
  import { formatKilometres, formatDuration } from '$lib/format';
  import type { FeedItem } from '$lib/types';
  import ActivityCard from '$lib/components/ActivityCard.svelte';

  let items: FeedItem[] = [];
  let cursor: string | null = null;
  let loading = true;
  let loadingMore = false;
  let error = '';

  onMount(load);

  async function load() {
    loading = true;
    error = '';
    try {
      const response = await api.feed();
      items = response.items;
      cursor = response.next_cursor;
    } catch (err) {
      error = String(err);
    } finally {
      loading = false;
    }
  }

  async function more() {
    if (!cursor || loadingMore) return;
    loadingMore = true;
    try {
      const response = await api.feed(cursor);
      items = [...items, ...response.items];
      cursor = response.next_cursor;
    } catch (err) {
      error = String(err);
    } finally {
      loadingMore = false;
    }
  }

  function updateItem(id: string, count: number, has: boolean) {
    items = items.map((item) =>
      item.id === id ? { ...item, kudos_count: count, has_kudos: has } : item
    );
  }

  $: visibleDistance = items.reduce((sum, item) => sum + item.distance_meters, 0);
  $: visibleMoving = items.reduce((sum, item) => sum + item.moving_seconds, 0);
</script>

<svelte:head>
  <title>Veloce / Feed</title>
</svelte:head>

<div class="page-head">
  <div>
    <div class="eyebrow eyebrow-accent">Activity feed</div>
    <h1>The long way round.</h1>
    <p>
      Sessions from people you follow and clubs you belong to. Every trace is stored as raw
      telemetry first, then processed into the line you see here.
    </p>
  </div>
  <div class="toolbar">
    <a class="btn" href="/upload">Upload GPX / FIT</a>
    <a class="btn btn-primary" href="/record">Start live</a>
  </div>
</div>

<div class="split">
  <section>
    {#if loading}
      <div class="empty"><span class="spinner"></span> Loading feed…</div>
    {:else if error}
      <div class="empty">
        <p>{error}</p>
        <button class="btn" on:click={load}>Try again</button>
      </div>
    {:else if items.length === 0}
      <div class="empty">
        <p>No activities yet.</p>
        <p class="tiny">Follow an athlete, join a club, or upload the first track.</p>
        <a class="btn" href="/upload">Upload a track</a>
      </div>
    {:else}
      <div class="feed">
        {#each items as item (item.id)}
          <ActivityCard {item} onkudos={(count, has) => updateItem(item.id, count, has)} />
        {/each}
      </div>

      {#if cursor}
        <div class="more">
          <button class="btn" on:click={more} disabled={loadingMore}>
            {loadingMore ? 'Loading' : 'Load older activities'}
          </button>
        </div>
      {/if}
    {/if}
  </section>

  <aside class="rail">
    <div class="panel">
      <div class="panel-head"><span class="eyebrow">On this page</span></div>
      <div class="stat-grid">
        <div class="stat">
          <div class="eyebrow">Distance</div>
          <div class="metric-value">{formatKilometres(visibleDistance)}<small>km</small></div>
        </div>
        <div class="stat">
          <div class="eyebrow">Moving</div>
          <div class="metric-value">{formatDuration(visibleMoving)}</div>
        </div>
      </div>
    </div>

    <div class="panel">
      <div class="panel-head"><span class="eyebrow">Quick start</span></div>
      <div class="rail-list">
        <a href="/record">
          <strong>Live recorder</strong>
          <span class="tiny">GPS HUD, offline buffer, beacon link.</span>
        </a>
        <a href="/upload">
          <strong>Import a file</strong>
          <span class="tiny">.gpx or .fit, parsed through the full pipeline.</span>
        </a>
        <a href="/heatmap">
          <strong>Global heatmap</strong>
          <span class="tiny">PostGIS vector tiles served by Martin.</span>
        </a>
        <a href="/explore">
          <strong>Segment explorer</strong>
          <span class="tiny">Search the map for climbs and efforts.</span>
        </a>
      </div>
    </div>

    {#if !$session}
      <div class="panel panel-body">
        <div class="eyebrow">Demo</div>
        <p class="tiny">
          Sign in with <span class="mono">lena</span> / <span class="mono">veloce-demo</span>
          after running the seed binary.
        </p>
        <a class="btn" href="/login">Sign in</a>
      </div>
    {/if}
  </aside>
</div>

<style>
  .feed {
    display: grid;
    gap: 16px;
  }

  .more {
    display: flex;
    justify-content: center;
    padding-top: 18px;
  }

  .rail {
    display: grid;
    gap: 14px;
  }

  .rail-list {
    display: grid;
  }

  .rail-list a {
    display: grid;
    gap: 2px;
    padding: 11px 14px;
    border-bottom: 1px solid var(--border);
  }

  .rail-list a:last-child {
    border-bottom: 0;
  }

  .rail-list a:hover {
    background: var(--surface);
  }

  .rail-list strong {
    font-size: 13px;
    font-weight: 600;
  }

  .rail-list a:hover strong {
    color: var(--accent);
  }

  .rail .panel-body {
    display: grid;
    gap: 10px;
  }
</style>
