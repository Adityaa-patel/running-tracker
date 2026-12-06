<script lang="ts">
  import { onDestroy } from 'svelte';
  import { goto } from '$app/navigation';
  import { api, websocketUrl } from '$lib/api';
  import { session } from '$lib/auth';
  import { formatDistance, formatDuration, formatPace, formatSpeed, sportLabel } from '$lib/format';
  import { Recorder, type RecorderUpdate } from '$lib/recorder';
  import { drawRoute, updateRouteCoordinates, drawEndpoint } from '$lib/mapHelpers';
  import type { LiveStartResponse, Sport } from '$lib/types';
  import MapCanvas from '$lib/components/MapCanvas.svelte';
  import { theme } from '$lib/theme';

  const sports: Sport[] = ['run', 'trail_run', 'ride', 'gravel_ride', 'mtb', 'hike', 'walk', 'swim'];

  const recorder = new Recorder();
  let stats: RecorderUpdate = recorder.snapshot();
  let sport: Sport = 'run';
  let title = '';
  let visibility = 'public';
  let simulator = !('__TAURI_INTERNALS__' in globalThis);
  let starting = false;
  let finishing = false;
  let error = '';
  let live: LiveStartResponse | null = null;
  let socket: WebSocket | null = null;
  let reconnect: ReturnType<typeof setTimeout> | null = null;
  let map: any = null;
  let drawStarted = false;
  let copied = false;
  let holdTimer: ReturnType<typeof setInterval> | null = null;
  let holdProgress = 0;
  let finishingHold = false;

  recorder.onUpdate = (update) => {
    stats = update;
    syncMap();
  };
  recorder.onBatch = sendBatch;

  async function start() {
    if (!$session || starting) return;
    starting = true;
    error = '';

    if (!simulator && !navigator.geolocation && !('__TAURI_INTERNALS__' in globalThis)) {
      error = 'No GPS is exposed here. Turn on the simulator or open the native app.';
      starting = false;
      return;
    }

    try {
      live = await api.liveStart({
        sport_type: sport,
        title: title || undefined,
        visibility: visibility as any
      });
      connectSocket();
      await recorder.start({ sessionId: live.activity_id, simulator }, simulator);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      starting = false;
    }
  }

  function connectSocket() {
    if (!live) return;
    socket = new WebSocket(websocketUrl(live.websocket));
    socket.onopen = () => {
      if (reconnect) clearTimeout(reconnect);
      reconnect = null;
    };
    socket.onclose = () => {
      if (stats.status === 'recording' || stats.status === 'paused') {
        reconnect = setTimeout(connectSocket, 4000);
      }
    };
    socket.onmessage = () => {};
  }

  async function sendBatch(points: any[]): Promise<boolean> {
    if (!socket || socket.readyState !== WebSocket.OPEN) return false;
    for (const point of points) {
      socket.send(
        JSON.stringify({
          lat: point.lat,
          lng: point.lng,
          elevation: point.elevation,
          heart_rate: point.heart_rate,
          cadence: point.cadence,
          watts: point.watts,
          temperature_c: point.temperature_c,
          speed_mps: point.speed_mps,
          accuracy_m: point.accuracy_m,
          battery_level: point.battery_level,
          recorded_at: point.recorded_at
        })
      );
    }
    return true;
  }

  function syncMap() {
    if (!map || recorder.track.length < 2) return;
    if (!drawStarted) {
      drawRoute(map, 'live-route', recorder.track, { color: $theme === 'dark' ? '#e05a2b' : '#d9381e', width: 4 });
      drawEndpoint(map, 'live-now', recorder.track[recorder.track.length - 1][0], recorder.track[recorder.track.length - 1][1], '#d9381e');
      map.jumpTo({ center: recorder.track[recorder.track.length - 1], zoom: 15.5 });
      drawStarted = true;
    } else {
      updateRouteCoordinates(map, 'live-route', recorder.track);
      const source = map.getSource('live-now') as any;
      if (source) {
        source.setData({
          type: 'Feature',
          properties: {},
          geometry: { type: 'Point', coordinates: recorder.track[recorder.track.length - 1] }
        });
      }
      map.easeTo({ center: recorder.track[recorder.track.length - 1], duration: 500 });
    }
  }

  function startHold() {
    if (finishingHold || stats.status === 'idle') return;
    finishingHold = true;
    holdProgress = 0;
    holdTimer = setInterval(() => {
      holdProgress += 0.05;
      if (holdProgress >= 1) {
        stopHold();
        void finish();
      }
    }, 55);
  }

  function stopHold() {
    finishingHold = false;
    holdProgress = 0;
    if (holdTimer) clearInterval(holdTimer);
    holdTimer = null;
  }

  async function finish() {
    if (!live || finishing) return;
    finishing = true;
    try {
      await recorder.finish();
      socket?.close();
      const activity = await api.liveFinish(live.activity_id);
      await goto(`/activities/${activity.id}`);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
      finishing = false;
    }
  }

  async function discard() {
    if (!live) return;
    if (!confirm('Discard this recording? The points will be deleted.')) return;
    socket?.close();
    await recorder.discard();
    try {
      await api.deleteActivity(live.activity_id);
    } catch {
      // The activity may not have flushed any points yet.
    }
    live = null;
    drawStarted = false;
    stats = recorder.snapshot();
  }

  async function copyBeacon() {
    if (!live) return;
    await navigator.clipboard.writeText(`${location.origin}/beacon/${live.beacon_token}`);
    copied = true;
    setTimeout(() => (copied = false), 1800);
  }

  function readyMap(instance: any) {
    map = instance;
    if (recorder.track.length > 1) {
      drawStarted = false;
      syncMap();
    }
  }

  $: pace = stats.currentSpeed;
  $: rolling = stats.rollingPace;
  $: isRun = sport === 'run' || sport === 'trail_run' || sport === 'hike' || sport === 'walk';

  onDestroy(() => {
    if (socket) socket.close();
    if (reconnect) clearTimeout(reconnect);
    if (live && stats.status !== 'idle') {
      void recorder.discard();
      void api.deleteActivity(live.activity_id);
    }
  });
</script>

<svelte:head>
  <title>Veloce / Live recorder</title>
</svelte:head>

{#if !$session}
  <div class="empty">
    <p>The live recorder needs an athlete session.</p>
    <a class="btn" href="/login">Sign in</a>
  </div>
{:else if !live}
  <div class="page-head">
    <div>
      <div class="eyebrow eyebrow-accent">Live recorder</div>
      <h1>Start where you are.</h1>
      <p>
        Points are buffered in IndexedDB and flushed every three seconds. The beacon is a
        signed, unguessable link that shows your position without an account.
      </p>
    </div>
  </div>

  <div class="split-left">
    <section class="panel">
      <div class="panel-head"><span class="eyebrow">Session</span></div>
      <div class="panel-body form-grid">
        <label class="field">
          <span>Sport</span>
          <select class="select" bind:value={sport}>
            {#each sports as item}
              <option value={item}>{sportLabel(item)}</option>
            {/each}
          </select>
        </label>

        <label class="field">
          <span>Title</span>
          <input class="input" bind:value={title} maxlength="140" placeholder="Evening loop" />
        </label>

        <label class="field">
          <span>Visibility</span>
          <select class="select" bind:value={visibility}>
            <option value="public">Public</option>
            <option value="followers">Followers</option>
            <option value="private">Private</option>
          </select>
        </label>

        <label class="switch">
          <input type="checkbox" bind:checked={simulator} />
          <span class="mono">Use GPS simulator</span>
        </label>

        <button class="btn btn-primary" on:click={start} disabled={starting}>
          {starting ? 'Starting' : 'Begin recording'}
        </button>

        {#if error}
          <p class="tiny error">{error}</p>
        {/if}
      </div>
    </section>

    <section class="panel">
      <div class="panel-head"><span class="eyebrow">What gets recorded</span></div>
      <div class="panel-body info">
        <p>Location, elevation, speed, heart rate, cadence, power and temperature when the device provides them.</p>
        <p>The server runs the same outlier rejection and smoothing pass used by file imports, so a ragged live trace becomes a clean activity.</p>
        <p class="tiny">On iOS and Android the Tauri geolocation plugin keeps the watch alive in the background.</p>
      </div>
    </section>
  </div>
{:else}
  <div class="recorder-head">
    <div>
      <span class="chip chip-live">● Recording</span>
      <span class="mono tiny">{live.activity_id.slice(0, 8)}</span>
    </div>
    <div class="toolbar">
      {#if stats.status === 'recording'}
        <button class="btn" on:click={() => recorder.pause()}>Pause</button>
      {:else if stats.status === 'paused'}
        <button class="btn" on:click={() => recorder.resume()}>Resume</button>
      {/if}
      <button class="btn btn-danger" on:click={discard} disabled={finishing}>Discard</button>
      <button
        class="btn btn-primary hold"
        on:pointerdown|preventDefault={startHold}
        on:pointerup={stopHold}
        on:pointerleave={stopHold}
        disabled={finishing}
      >
        <span class="hold-fill" style={`width:${holdProgress * 100}%`}></span>
        <span class="hold-label">{finishing ? 'Finishing' : 'Hold to finish'}</span>
      </button>
    </div>
  </div>

  <div class="live-grid">
    <section class="map-frame">
      <MapCanvas
        center={stats.lastPoint ? [stats.lastPoint.lng, stats.lastPoint.lat] : [6.8694, 45.9237]}
        zoom={stats.lastPoint ? 15.5 : 13}
        heightClass="map-full"
        onready={readyMap}
      />
      <div class="map-overlay tl">
        <div class="mono tiny">{sportLabel(sport)} · {new Date().toLocaleTimeString()}</div>
        {#if stats.accuracy}
          <div class="mono tiny">±{Math.round(stats.accuracy)} m</div>
        {/if}
      </div>
      {#if stats.error}
        <div class="map-overlay tr error-box">
          <div class="mono tiny">{stats.error}</div>
          <button class="btn btn-ghost" on:click={() => { stats = recorder.snapshot(); error = ''; }}>Dismiss</button>
        </div>
      {/if}
    </section>

    <aside class="hud">
      <div class="hud-cell hud-main">
        <div class="eyebrow">Elapsed</div>
        <div class="big-number mono">{formatDuration(stats.elapsed)}</div>
      </div>
      <div class="hud-cell hud-main">
        <div class="eyebrow">Distance</div>
        <div class="big-number mono">{formatDistance(stats.distance)}<small>{stats.distance >= 1000 ? 'km' : 'm'}</small></div>
      </div>
      <div class="hud-cell">
        <div class="eyebrow">{isRun ? 'Pace' : 'Speed'}</div>
        <div class="hud-number mono">
          {isRun ? formatPace(pace) : formatSpeed(pace)}<small>{isRun ? '/km' : 'km/h'}</small>
        </div>
      </div>
      <div class="hud-cell">
        <div class="eyebrow">30s {isRun ? 'pace' : 'speed'}</div>
        <div class="hud-number mono">
          {isRun ? formatPace(rolling) : formatSpeed(rolling)}<small>{isRun ? '/km' : 'km/h'}</small>
        </div>
      </div>
      <div class="hud-cell">
        <div class="eyebrow">Elev gain</div>
        <div class="hud-number mono">{Math.round(stats.elevationGain)}<small>m</small></div>
      </div>
      <div class="hud-cell">
        <div class="eyebrow">Points</div>
        <div class="hud-number mono">{stats.points}</div>
      </div>
      <div class="hud-cell wide">
        <div class="eyebrow">Beacon</div>
        <div class="beacon-row">
          <a class="mono tiny" href={`/beacon/${live.beacon_token}`}>Open viewer</a>
          <button class="btn btn-ghost" on:click={copyBeacon}>{copied ? 'Copied' : 'Copy link'}</button>
        </div>
      </div>
    </aside>
  </div>

  {#if error}
    <div class="empty error-box"><p>{error}</p></div>
  {/if}
{/if}

<style>
  .switch {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 0;
  }

  .switch input {
    accent-color: var(--accent);
  }

  .switch span {
    font-size: 11px;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--ink-secondary);
  }

  .info {
    display: grid;
    gap: 10px;
    font-size: 13px;
    color: var(--ink-secondary);
  }

  .recorder-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 14px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--border);
  }

  .recorder-head > div {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .live-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    gap: 14px;
    align-items: start;
  }

  .hud {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    border-top: 1px solid var(--border);
    border-left: 1px solid var(--border);
  }

  .hud-cell {
    padding: 12px;
    border-right: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
    background: var(--surface-raised);
    min-height: 86px;
  }

  .hud-main {
    min-height: 108px;
  }

  .hud-cell.wide {
    grid-column: 1 / -1;
  }

  .big-number {
    font-size: clamp(34px, 4.2vw, 56px);
    font-weight: 500;
    letter-spacing: -0.06em;
    line-height: 1;
    margin-top: 8px;
  }

  .big-number small {
    font-size: 12px;
    letter-spacing: 0;
    color: var(--ink-secondary);
    margin-left: 3px;
  }

  .hud-number {
    font-size: clamp(22px, 2.6vw, 34px);
    font-weight: 500;
    letter-spacing: -0.04em;
    margin-top: 6px;
  }

  .hud-number small {
    font-size: 10px;
    letter-spacing: 0;
    color: var(--ink-secondary);
    margin-left: 2px;
  }

  .beacon-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-top: 8px;
  }

  .beacon-row a {
    color: var(--accent);
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .hold {
    position: relative;
    overflow: hidden;
    min-width: 132px;
  }

  .hold-fill {
    position: absolute;
    inset: 0 auto 0 0;
    background: rgba(255, 255, 255, 0.24);
    pointer-events: none;
  }

  .hold-label {
    position: relative;
  }

  .error {
    color: var(--accent);
  }

  .error-box {
    border-color: var(--accent);
    color: var(--accent);
    max-width: 380px;
  }

  @media (max-width: 980px) {
    .live-grid {
      grid-template-columns: minmax(0, 1fr);
    }

    .recorder-head {
      align-items: flex-start;
      flex-direction: column;
    }
  }
</style>
