<script lang="ts">
  import { onDestroy } from 'svelte';
  import { page } from '$app/stores';
  import { goto } from '$app/navigation';
  import { api } from '$lib/api';
  import { session } from '$lib/auth';
  import {
    formatDate,
    formatDistance,
    formatDuration,
    formatKilometres,
    formatPace,
    formatSpeed,
    gradientColor,
    sportLabel
  } from '$lib/format';
  import type { ActivityDetail, Gear, Segment, StreamPoint } from '$lib/types';
  import MapCanvas from '$lib/components/MapCanvas.svelte';
  import TelemetryChart from '$lib/components/TelemetryChart.svelte';
  import KudosButton from '$lib/components/KudosButton.svelte';
  import CommentThread from '$lib/components/CommentThread.svelte';
  import { theme } from '$lib/theme';
  import {
    drawEndpoint,
    drawRoute,
    fitRoute
  } from '$lib/mapHelpers';

  let detail: ActivityDetail | null = null;
  let loading = true;
  let error = '';
  let map: any = null;
  let mapReady = false;
  let hasFitted = false;
  let gradientMode: 'solid' | 'pace' | 'grade' | 'heart' = 'solid';
  let splitUnit: 'km' | 'mi' = 'km';
  let scrubIndex: number | null = null;
  let replaying = false;
  let replayTimer: ReturnType<typeof setInterval> | null = null;
  let replaySpeed = 20;
  let showComments = false;
  let selectedEffort: string | null = null;

  let showSegmentForm = false;
  let segmentStart = 0;
  let segmentEnd = 0;
  let segmentName = '';
  let segmentError = '';
  let creatingSegment = false;
  let createdSegment: Segment | null = null;

  let cumulative: number[] = [];
  let loadedId = '';

  let editing = false;
  let editBusy = false;
  let editError = '';
  let gear: Gear[] = [];
  let editForm = {
    title: '',
    description: '',
    sport_type: 'run',
    visibility: 'public',
    gear_id: ''
  };

  let photoFile: File | null = null;
  let photoCaption = '';
  let photoBusy = false;
  let photoError = '';
  let shared = false;

  const sports = ['run', 'trail_run', 'ride', 'gravel_ride', 'mtb', 'hike', 'walk', 'swim'];

  $: currentId = $page.params.id ?? '';
  $: if (currentId && currentId !== loadedId) void load();

  async function load() {
    if (!currentId) return;
    stopReplay();
    loadedId = currentId;
    loading = true;
    error = '';
    try {
      detail = await api.activity(currentId);
      hasFitted = false;
      cumulative = buildCumulative(detail.streams);
      segmentStart = Math.floor(detail.streams.length * 0.12);
      segmentEnd = Math.floor(detail.streams.length * 0.46);
      if (segmentEnd <= segmentStart) segmentEnd = Math.min(segmentStart + 1, detail.streams.length - 1);
      await tick();
      renderMap();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  function tick() {
    return new Promise((resolve) => setTimeout(resolve, 0));
  }

  $: activity = detail?.activity;
  $: streams = detail?.streams ?? [];
  $: coords = streams.map((point) => [point.lng, point.lat] as [number, number]);
  $: isRide = activity?.sport_type === 'ride' || activity?.sport_type === 'gravel_ride' || activity?.sport_type === 'mtb';
  $: splits = (activity?.splits_json ?? []).filter((split) => split.unit === splitUnit);

  function buildCumulative(points: StreamPoint[]): number[] {
    const distances: number[] = [];
    let total = 0;
    for (let index = 0; index < points.length; index += 1) {
      if (index > 0) {
        const previous = points[index - 1];
        const current = points[index];
        total += haversine(previous.lat, previous.lng, current.lat, current.lng);
      }
      distances.push(total);
    }
    return distances;
  }

  function haversine(lat1: number, lng1: number, lat2: number, lng2: number): number {
    const radius = 6_371_008.8;
    const phi1 = (lat1 * Math.PI) / 180;
    const phi2 = (lat2 * Math.PI) / 180;
    const dPhi = ((lat2 - lat1) * Math.PI) / 180;
    const dLambda = ((lng2 - lng1) * Math.PI) / 180;
    const a = Math.sin(dPhi / 2) ** 2 + Math.cos(phi1) * Math.cos(phi2) * Math.sin(dLambda / 2) ** 2;
    return 2 * radius * Math.atan2(Math.sqrt(a), Math.sqrt(1 - a));
  }

  function renderMap() {
    if (!map || !mapReady || coords.length < 2) return;
    const color = $theme === 'dark' ? '#e05a2b' : '#d9381e';
    const gradient = gradientMode === 'solid' ? [] : buildGradient();
    drawRoute(map, 'activity-route', coords, {
      color,
      width: 4,
      gradient: gradient.length > 1 ? gradient : undefined
    });
    drawEndpoint(map, 'start-point', coords[0][0], coords[0][1], '#2f6b48');
    drawEndpoint(map, 'end-point', coords[coords.length - 1][0], coords[coords.length - 1][1], color);
    ensureScrubLayer();
    map.easeTo({ pitch: 52, duration: 0 });
    if (!hasFitted) {
      fitRoute(map, coords);
      hasFitted = true;
    }
  }

  function buildGradient(): [number, string][] {
    if (streams.length < 2) return [];
    const step = Math.max(1, Math.floor(streams.length / 26));
    const fast = Math.max(...streams.map((point) => point.speed_mps ?? 0), 0.1);
    const slow = Math.min(...streams.map((point) => point.speed_mps ?? fast));
    const maxHr = Math.max(...streams.map((point) => point.heart_rate ?? 0), 120);
    const stops: [number, string][] = [];

    for (let index = 0; index < streams.length; index += step) {
      const point = streams[index];
      const progress = index / (streams.length - 1);
      let color = '#d9381e';
      if (gradientMode === 'pace') {
        const speed = point.speed_mps ?? slow;
        const ratio = (speed - slow) / Math.max(fast - slow, 0.1);
        color = gradientColor(1 - ratio, $theme === 'dark');
      } else if (gradientMode === 'grade') {
        const grade = point.grade_percent ?? 0;
        color = grade > 2 ? '#d9381e' : grade < -2 ? '#5b7f6a' : '#a8a397';
      } else if (gradientMode === 'heart') {
        const ratio = (point.heart_rate ?? 100) / maxHr;
        color = ratio > 0.85 ? '#d9381e' : ratio > 0.7 ? '#c77b45' : '#8c8a82';
      }
      stops.push([progress, color]);
    }

    stops.push([1, stops[stops.length - 1]?.[1] ?? '#d9381e']);
    return stops;
  }

  function ensureScrubLayer() {
    if (!map || map.getSource('scrub-point')) return;
    map.addSource('scrub-point', {
      type: 'geojson',
      data: { type: 'Feature', properties: {}, geometry: { type: 'Point', coordinates: coords[0] ?? [0, 0] } }
    });
    map.addLayer({
      id: 'scrub-point-circle',
      type: 'circle',
      source: 'scrub-point',
      paint: {
        'circle-radius': 7,
        'circle-color': '#ffffff',
        'circle-stroke-color': '#d9381e',
        'circle-stroke-width': 2
      }
    });
  }

  function moveScrub(index: number | null) {
    scrubIndex = index;
    if (!map || index == null || !coords[index]) return;
    const source = map.getSource('scrub-point') as any;
    source?.setData({
      type: 'Feature',
      properties: {},
      geometry: { type: 'Point', coordinates: coords[index] }
    });
    map.easeTo({ center: coords[index], duration: 180 });
  }

  function setGradient(mode: typeof gradientMode) {
    gradientMode = mode;
    renderMap();
  }

  function toggleReplay() {
    if (replaying) {
      stopReplay();
      return;
    }
    if (coords.length < 2) return;
    replaying = true;
    let index = scrubIndex ?? 0;
    const step = Math.max(1, Math.round(replaySpeed / 10));
    replayTimer = setInterval(() => {
      index = (index + step) % coords.length;
      moveScrub(index);
      if (index >= coords.length - 1) stopReplay();
    }, 90);
  }

  function stopReplay() {
    replaying = false;
    if (replayTimer) clearInterval(replayTimer);
    replayTimer = null;
  }

  async function toggleKudos() {
    if (!detail || !$session) return;
    const was = detail.has_kudos;
    detail = {
      ...detail,
      has_kudos: !was,
      kudos_count: detail.kudos_count + (was ? -1 : 1)
    };
    try {
      const result = was ? await api.removeKudos(detail.activity.id) : await api.addKudos(detail.activity.id);
      detail = { ...detail, kudos_count: result.kudos_count, has_kudos: result.has_kudos };
    } catch {
      detail = {
        ...detail,
        has_kudos: was,
        kudos_count: detail.kudos_count + (was ? 1 : -1)
      };
    }
  }

  async function openEffort(segmentId: string) {
    selectedEffort = segmentId;
    try {
      const segment = await api.segment(segmentId);
      const geometry = JSON.parse(segment.segment.geojson);
      const line = geometry.coordinates as [number, number][];
      if (map && line.length > 1) {
        drawRoute(map, 'effort-line', line, {
          color: $theme === 'dark' ? 'rgba(255,255,255,0.7)' : 'rgba(255,255,255,0.75)',
          width: 8,
          casing: false
        });
        fitRoute(map, line, 90);
        map.easeTo({ pitch: 55, duration: 600 });
      }
    } catch (err) {
      error = String(err);
    }
  }

  async function createSegment() {
    if (!activity || creatingSegment) return;
    creatingSegment = true;
    segmentError = '';
    try {
      createdSegment = await api.createSegment({
        activity_id: activity.id,
        name: segmentName.trim() || 'New segment',
        start_index: Math.min(segmentStart, segmentEnd - 1),
        end_index: Math.max(segmentEnd, segmentStart + 1)
      });
      showSegmentForm = false;
      segmentName = '';
    } catch (err) {
      segmentError = err instanceof Error ? err.message : String(err);
    } finally {
      creatingSegment = false;
    }
  }

  async function exportGpx() {
    if (!activity) return;
    try {
      await api.downloadGpx(activity.id, `${activity.title}.gpx`);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function openEdit() {
    if (!activity) return;
    editForm = {
      title: activity.title,
      description: activity.description ?? '',
      sport_type: activity.sport_type,
      visibility: activity.visibility,
      gear_id: activity.gear_id ?? ''
    };
    editing = true;
    editError = '';
    if (gear.length === 0) {
      try {
        gear = await api.gear();
      } catch {
        gear = [];
      }
    }
  }

  async function saveEdit() {
    if (!activity || editBusy) return;
    editBusy = true;
    editError = '';
    try {
      const updated = await api.updateActivity(activity.id, {
        title: editForm.title.trim(),
        description: editForm.description.trim(),
        sport_type: editForm.sport_type,
        visibility: editForm.visibility,
        gear_id: editForm.gear_id || undefined
      });
      detail = detail ? { ...detail, activity: updated } : detail;
      editing = false;
    } catch (err) {
      editError = err instanceof Error ? err.message : String(err);
    } finally {
      editBusy = false;
    }
  }

  async function deleteActivity() {
    if (!activity || !confirm('Delete this activity and its raw file?')) return;
    try {
      await api.deleteActivity(activity.id);
      await goto('/');
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  function choosePhoto(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    photoFile = input.files?.[0] ?? null;
  }

  async function uploadPhoto() {
    if (!activity || !photoFile || photoBusy) return;
    photoBusy = true;
    photoError = '';
    const form = new FormData();
    form.set('file', photoFile);
    if (photoCaption.trim()) form.set('caption', photoCaption.trim());
    try {
      const photo = await api.uploadPhoto(activity.id, form);
      detail = detail ? { ...detail, photos: [...detail.photos, photo] } : detail;
      photoFile = null;
      photoCaption = '';
    } catch (err) {
      photoError = err instanceof Error ? err.message : String(err);
    } finally {
      photoBusy = false;
    }
  }

  async function deletePhoto(photoId: string) {
    if (!detail || !confirm('Delete this photo?')) return;
    try {
      await api.deletePhoto(photoId);
      detail = { ...detail, photos: detail.photos.filter((photo) => photo.id !== photoId) };
    } catch (err) {
      photoError = err instanceof Error ? err.message : String(err);
    }
  }

  async function shareActivity() {
    if (!activity) return;
    const url = typeof location !== 'undefined' ? location.href : '';
    try {
      if (navigator.share) {
        await navigator.share({ title: activity.title, url });
      } else {
        await navigator.clipboard.writeText(url);
        shared = true;
        setTimeout(() => (shared = false), 1800);
      }
    } catch {
      // Sharing was cancelled; no user-facing error needed.
    }
  }

  function fmtPaceSeconds(seconds: number): string {
    if (!seconds) return '—';
    return `${Math.floor(seconds / 60)}:${String(Math.round(seconds % 60)).padStart(2, '0')}`;
  }

  $: selectionDistance =
    segmentEnd > segmentStart && cumulative.length > segmentEnd
      ? cumulative[segmentEnd] - cumulative[segmentStart]
      : 0;
  $: selectionGain = computeGain(segmentStart, segmentEnd);

  function computeGain(start: number, end: number): number {
    if (!streams.length || end <= start) return 0;
    let gain = 0;
    let reference = streams[start]?.elevation_m ?? null;
    for (let index = start + 1; index <= end && index < streams.length; index += 1) {
      const elevation = streams[index].elevation_m;
      if (elevation == null || reference == null) {
        reference = elevation ?? reference;
        continue;
      }
      const delta = elevation - reference;
      if (delta >= 1.5) {
        gain += delta;
        reference = elevation;
      } else if (delta <= -1.5) {
        reference = elevation;
      }
    }
    return Math.round(gain);
  }

  onDestroy(() => {
    stopReplay();
  });
</script>

<svelte:head>
  <title>{activity ? `${activity.title} / Veloce` : 'Veloce / Activity'}</title>
</svelte:head>

{#if loading}
  <div class="empty"><span class="spinner"></span> Loading activity…</div>
{:else if error && !detail}
  <div class="empty">
    <p>{error}</p>
    <a class="btn" href="/">Back to feed</a>
  </div>
{:else if detail && activity}
  <div class="detail-head">
    <div>
      <div class="eyebrow">
        <a href={`/athletes/${activity.athlete_username}`}>{activity.athlete_display_name}</a>
        · {formatDate(activity.start_time)} · {sportLabel(activity.sport_type)}
      </div>
      <h1>{activity.title}</h1>
      {#if activity.description}
        <p>{activity.description}</p>
      {/if}
    </div>
    <div class="toolbar">
      <button class="btn" on:click={shareActivity}>{shared ? 'Link copied' : 'Share'}</button>
      <button class="btn" on:click={exportGpx}>Export GPX</button>
      {#if detail.is_owner}
        <button class="btn" on:click={openEdit}>Edit</button>
        <a class="btn" href="/settings">Privacy</a>
        <button class="btn btn-danger" on:click={deleteActivity}>Delete</button>
      {/if}
    </div>
  </div>

  {#if editing}
    <section class="panel edit-activity">
      <div class="panel-head">
        <span class="eyebrow">Edit activity</span>
        <button class="btn btn-ghost" on:click={() => (editing = false)}>Close</button>
      </div>
      <form class="panel-body form-grid" on:submit|preventDefault={saveEdit}>
        <div class="grid grid-2">
          <label class="field">
            <span>Title</span>
            <input class="input" bind:value={editForm.title} maxlength="140" required />
          </label>
          <label class="field">
            <span>Sport</span>
            <select class="select" bind:value={editForm.sport_type}>
              {#each sports as item}
                <option value={item}>{sportLabel(item as any)}</option>
              {/each}
            </select>
          </label>
        </div>
        <label class="field">
          <span>Description</span>
          <textarea class="textarea" bind:value={editForm.description} maxlength="4000"></textarea>
        </label>
        <div class="grid grid-2">
          <label class="field">
            <span>Visibility</span>
            <select class="select" bind:value={editForm.visibility}>
              <option value="public">Public</option>
              <option value="followers">Followers</option>
              <option value="private">Private</option>
            </select>
          </label>
          <label class="field">
            <span>Gear</span>
            <select class="select" bind:value={editForm.gear_id}>
              <option value="">No gear change</option>
              {#each gear.filter((entry) => !entry.retired || entry.id === editForm.gear_id) as entry}
                <option value={entry.id}>{entry.name}</option>
              {/each}
            </select>
          </label>
        </div>
        {#if editError}<p class="tiny error">{editError}</p>{/if}
        <div class="toolbar">
          <button class="btn btn-primary" type="submit" disabled={editBusy}>
            {editBusy ? 'Saving' : 'Save changes'}
          </button>
          <button class="btn btn-ghost" type="button" on:click={() => (editing = false)}>Cancel</button>
        </div>
      </form>
    </section>
  {/if}

  <div class="map-wrap">
    <MapCanvas
      heightClass="map-full"
      center={coords[0] ?? [6.8694, 45.9237]}
      zoom={12}
      pitch={52}
      onready={(instance) => {
        map = instance;
        mapReady = true;
        renderMap();
      }}
    />
    <div class="map-overlay tl mode-switch">
      {#each [
        ['solid', 'Solid'],
        ['pace', isRide ? 'Speed' : 'Pace'],
        ['grade', 'Grade'],
        ['heart', 'Heart']
      ] as mode}
        <button
          class="btn btn-ghost"
          class:btn-primary={gradientMode === mode[0]}
          on:click={() => setGradient(mode[0] as any)}
        >
          {mode[1]}
        </button>
      {/each}
    </div>
    <div class="map-overlay tr replay">
      <select class="select compact" bind:value={replaySpeed} aria-label="Replay speed">
        <option value={10}>10×</option>
        <option value={20}>20×</option>
        <option value={50}>50×</option>
      </select>
      <button class="btn" on:click={toggleReplay}>{replaying ? 'Stop' : 'Flythrough'}</button>
    </div>
    <div class="map-overlay bl">
      <div class="map-legend">
        <span class="legend-line" style={`background:${$theme === 'dark' ? '#e05a2b' : '#d9381e'}`}></span>
        {gradientMode === 'solid' ? 'Route' : `${gradientMode} encoding`}
      </div>
    </div>
  </div>

  <div class="tray">
    <div class="stat-grid detail-stats">
      <div class="stat">
        <div class="eyebrow">Distance</div>
        <div class="metric-value">{formatDistance(activity.distance_meters)}<small>{activity.distance_meters >= 1000 ? 'km' : 'm'}</small></div>
      </div>
      <div class="stat">
        <div class="eyebrow">Moving</div>
        <div class="metric-value">{formatDuration(activity.moving_seconds)}</div>
      </div>
      <div class="stat">
        <div class="eyebrow">Elapsed</div>
        <div class="metric-value">{formatDuration(activity.elapsed_seconds)}</div>
      </div>
      <div class="stat">
        <div class="eyebrow">Elev gain</div>
        <div class="metric-value">{Math.round(activity.elevation_gain_meters)}<small>m</small></div>
      </div>
      <div class="stat">
        <div class="eyebrow">Avg {isRide ? 'speed' : 'pace'}</div>
        <div class="metric-value">{isRide ? formatSpeed(activity.avg_speed_mps) : formatPace(activity.avg_speed_mps)}<small>{isRide ? 'km/h' : '/km'}</small></div>
      </div>
      <div class="stat">
        <div class="eyebrow">Avg HR</div>
        <div class="metric-value">{activity.avg_hr ?? '—'}<small>bpm</small></div>
      </div>
      <div class="stat">
        <div class="eyebrow">Power</div>
        <div class="metric-value">{activity.normalized_power ?? activity.avg_watts ?? '—'}<small>W</small></div>
      </div>
      <div class="stat">
        <div class="eyebrow">Relative effort</div>
        <div class="metric-value">{activity.relative_effort ?? '—'}</div>
      </div>
    </div>

    <TelemetryChart
      {streams}
      sport={activity.sport_type}
      onscrub={moveScrub}
      externalIndex={scrubIndex}
      height={286}
    />
  </div>

  <div class="detail-actions">
    <KudosButton
      count={detail.kudos_count}
      active={detail.has_kudos}
      disabled={!$session}
      onclick={toggleKudos}
    />
    <button class="btn btn-ghost" on:click={() => (showComments = !showComments)}>
      Comments <span class="mono">{detail.comment_count}</span>
    </button>
    {#if detail.is_owner && streams.length > 1}
      <button class="btn" on:click={() => (showSegmentForm = !showSegmentForm)}>
        {showSegmentForm ? 'Close segment' : 'Create segment'}
      </button>
    {/if}
    <span class="mono tiny">{activity.visibility}</span>
  </div>

  {#if detail.photos.length > 0 || detail.is_owner}
    <section class="panel photo-block">
      <div class="panel-head">
        <span class="eyebrow">Photos</span>
        <span class="mono tiny">{detail.photos.length}</span>
      </div>
      {#if detail.photos.length > 0}
        <div class="photo-grid">
          {#each detail.photos as photo (photo.id)}
            <figure class="photo">
              <img src={photo.url} alt={photo.caption ?? 'Activity photo'} loading="lazy" />
              <figcaption>
                {#if photo.caption}<span class="tiny">{photo.caption}</span>{/if}
                {#if detail.is_owner}
                  <button class="btn btn-ghost" on:click={() => deletePhoto(photo.id)}>Remove</button>
                {/if}
              </figcaption>
            </figure>
          {/each}
        </div>
      {/if}
      {#if detail.is_owner}
        <div class="photo-upload">
          <label class="field">
            <span>Add a photo</span>
            <input class="input" type="file" accept="image/jpeg,image/png,image/webp" on:change={choosePhoto} />
          </label>
          <label class="field">
            <span>Caption</span>
            <input class="input" bind:value={photoCaption} maxlength="280" placeholder="Optional" />
          </label>
          <button class="btn" on:click={uploadPhoto} disabled={!photoFile || photoBusy}>
            {photoBusy ? 'Uploading' : 'Upload'}
          </button>
        </div>
      {/if}
      {#if photoError}<p class="tiny error">{photoError}</p>{/if}
    </section>
  {/if}

  {#if showComments}
    <div class="panel">
      <CommentThread
        activityId={activity.id}
        oncount={(count) => (detail = detail ? { ...detail, comment_count: count } : detail)}
      />
    </div>
  {/if}

  {#if showSegmentForm && detail.is_owner && streams.length > 1}
    <section class="panel segment-maker">
      <div class="panel-head">
        <span class="eyebrow">New segment</span>
        <span class="mono tiny">
          {formatKilometres(selectionDistance)} km · {selectionGain} m gain
        </span>
      </div>
      <div class="panel-body form-grid">
        <label class="field">
          <span>Name</span>
          <input class="input" bind:value={segmentName} maxlength="140" placeholder="Upper switchbacks" />
        </label>

        <div class="range-row">
          <label class="field">
            <span>Start · index {segmentStart}</span>
            <input
              class="range"
              type="range"
              min="0"
              max={Math.max(0, streams.length - 2)}
              bind:value={segmentStart}
              on:input={() => {
                if (segmentEnd <= segmentStart) segmentEnd = segmentStart + 1;
              }}
            />
          </label>
          <label class="field">
            <span>End · index {segmentEnd}</span>
            <input
              class="range"
              type="range"
              min="1"
              max={Math.max(1, streams.length - 1)}
              bind:value={segmentEnd}
              on:input={() => {
                if (segmentStart >= segmentEnd) segmentStart = segmentEnd - 1;
              }}
            />
          </label>
        </div>

        {#if createdSegment}
          <p class="tiny">
            Segment created. <a class="accent" href={`/segments/${createdSegment.id}`}>Open leaderboard</a>
          </p>
        {/if}
        {#if segmentError}
          <p class="tiny error">{segmentError}</p>
        {/if}

        <button class="btn btn-primary" on:click={createSegment} disabled={creatingSegment}>
          {creatingSegment ? 'Saving' : 'Create and backfill efforts'}
        </button>
      </div>
    </section>
  {/if}

  <div class="detail-lower">
    <section class="panel">
      <div class="panel-head">
        <span class="eyebrow">Splits</span>
        <div class="toolbar">
          <button class="btn btn-ghost" class:btn-primary={splitUnit === 'km'} on:click={() => (splitUnit = 'km')}>km</button>
          <button class="btn btn-ghost" class:btn-primary={splitUnit === 'mi'} on:click={() => (splitUnit = 'mi')}>mi</button>
        </div>
      </div>
      {#if splits.length === 0}
        <div class="panel-body tiny">No splits for this activity.</div>
      {:else}
        <table class="table">
          <thead>
            <tr>
              <th>#</th>
              <th>Split</th>
              <th>Time</th>
              <th>Pace</th>
              <th>Elev</th>
              <th>HR</th>
            </tr>
          </thead>
          <tbody>
            {#each splits as split}
              <tr>
                <td class="mono">{split.index}</td>
                <td class="mono">{(split.distance_m / (splitUnit === 'km' ? 1000 : 1609.344)).toFixed(2)} {splitUnit}{#if split.partial}<span class="tag"> partial</span>{/if}</td>
                <td class="mono">{formatDuration(split.elapsed_seconds)}</td>
                <td class="mono">{fmtPaceSeconds(split.pace_sec_per_unit)}</td>
                <td class="mono" class:positive={split.elevation_delta_m > 0}>
                  {split.elevation_delta_m > 0 ? '+' : ''}{Math.round(split.elevation_delta_m)} m
                </td>
                <td class="mono">{split.avg_hr ? Math.round(split.avg_hr) : '—'}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>

    <section class="panel">
      <div class="panel-head">
        <span class="eyebrow">Matched segments</span>
        {#if selectedEffort}
          <a class="btn btn-ghost" href={`/segments/${selectedEffort}`}>Open segment</a>
        {/if}
      </div>
      {#if detail.efforts.length === 0}
        <div class="panel-body tiny">No segment efforts matched this activity yet.</div>
      {:else}
        <div class="hairline-list">
          {#each detail.efforts as effort}
            <button
              class="effort"
              class:selected={selectedEffort === effort.segment_id}
              on:click={() => openEffort(effort.segment_id)}
            >
              <span class="effort-main">
                <span class="effort-name">{effort.segment_name}</span>
                <span class="tiny mono">
                  {effort.is_kom ? 'KOM' : effort.pr_rank ? `PR ${effort.pr_rank}` : '—'}
                  · {formatDate(effort.achieved_at)}
                </span>
              </span>
              <span class="effort-time mono">
                {formatDuration(effort.elapsed_seconds)}
                <span class="tiny">{isRide ? formatSpeed(effort.avg_speed_mps) : formatPace(effort.avg_speed_mps)}</span>
              </span>
            </button>
          {/each}
        </div>
      {/if}
    </section>
  </div>

  {#if error}
    <div class="empty error-box"><p>{error}</p></div>
  {/if}
{/if}

<style>
  .detail-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 24px;
    margin-bottom: 16px;
  }

  .detail-head > div:first-child {
    display: grid;
    gap: 8px;
    max-width: 820px;
  }

  .detail-head p {
    color: var(--ink-secondary);
    max-width: 70ch;
  }

  .detail-head .eyebrow a {
    color: var(--accent);
  }

  .map-wrap {
    position: relative;
  }

  .mode-switch {
    display: flex;
    gap: 0;
    padding: 0;
  }

  .mode-switch .btn {
    border: 0;
    border-right: 1px solid var(--border);
    padding: 7px 10px;
  }

  .mode-switch .btn:last-child {
    border-right: 0;
  }

  .replay {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px;
  }

  .compact {
    width: auto;
    padding: 5px 8px;
    font-family: var(--font-mono);
    font-size: 11px;
  }

  .legend-line {
    display: inline-block;
    width: 22px;
    height: 3px;
  }

  .tray {
    margin-top: 12px;
    display: grid;
    gap: 10px;
  }

  .edit-activity {
    margin-bottom: 14px;
  }

  .detail-stats {
    grid-template-columns: repeat(8, minmax(0, 1fr));
  }

  .detail-stats .stat {
    min-height: 72px;
    padding: 9px 11px;
  }

  .detail-stats .metric-value {
    font-size: clamp(16px, 1.6vw, 24px);
  }

  .detail-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 14px 0;
    border-bottom: 1px solid var(--border);
    margin-bottom: 14px;
  }

  .photo-block {
    margin-bottom: 14px;
  }

  .photo-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 1px;
    background: var(--border);
  }

  .photo {
    margin: 0;
    background: var(--surface-raised);
  }

  .photo img {
    display: block;
    width: 100%;
    aspect-ratio: 4 / 3;
    object-fit: cover;
  }

  .photo figcaption {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 7px 9px;
    min-height: 38px;
  }

  .photo-upload {
    display: grid;
    grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr) auto;
    gap: 10px;
    align-items: end;
    padding: 12px 14px;
    border-top: 1px solid var(--border);
  }

  .detail-actions .mono.tiny {
    margin-left: auto;
    text-transform: uppercase;
    letter-spacing: 0.08em;
  }

  .segment-maker {
    margin-bottom: 14px;
  }

  .range-row {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 18px;
  }

  .range {
    width: 100%;
    accent-color: var(--accent);
  }

  .detail-lower {
    display: grid;
    grid-template-columns: minmax(0, 1.35fr) minmax(320px, 0.65fr);
    gap: 14px;
    align-items: start;
  }

  .positive {
    color: var(--positive);
  }

  .effort {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    width: 100%;
    background: transparent;
    border: 0;
    border-bottom: 1px solid var(--border);
    padding: 11px 13px;
    text-align: left;
  }

  .effort:last-child {
    border-bottom: 0;
  }

  .effort:hover,
  .effort.selected {
    background: var(--accent-soft);
  }

  .effort-main {
    display: grid;
    gap: 2px;
  }

  .effort-name {
    font-size: 13px;
    font-weight: 600;
  }

  .effort-time {
    display: grid;
    justify-items: end;
    gap: 2px;
    font-size: 14px;
  }

  .accent {
    color: var(--accent);
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .error {
    color: var(--accent);
  }

  .error-box {
    border-color: var(--accent);
    color: var(--accent);
  }

  @media (max-width: 1100px) {
    .detail-stats {
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }

    .detail-lower {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  @media (max-width: 760px) {
    .detail-head,
    .detail-actions {
      flex-direction: column;
      align-items: flex-start;
    }

    .detail-stats {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }

    .range-row {
      grid-template-columns: minmax(0, 1fr);
    }

    .photo-upload {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
