<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { page } from '$app/stores';
  import { API_BASE, api } from '$lib/api';
  import { formatDistance, formatDuration, formatPace, formatSpeed, sportLabel } from '$lib/format';
  import type { BeaconView } from '$lib/types';
  import MapCanvas from '$lib/components/MapCanvas.svelte';
  import { drawEndpoint, drawRoute, updateRouteCoordinates } from '$lib/mapHelpers';

  let beacon: BeaconView | null = null;
  let error = '';
  let loading = true;
  let socket: WebSocket | null = null;
  let reconnect: ReturnType<typeof setTimeout> | null = null;
  let map: any = null;
  let mapReady = false;
  let trail: [number, number][] = [];
  let lastPoint: { lat: number; lng: number; recorded_at: string; elapsed_sec: number; speed_mps: number | null } | null = null;
  let elapsed = 0;
  let distance = 0;
  let battery: number | null = null;
  let finished = false;

  onMount(load);

  async function load() {
    loading = true;
    try {
      beacon = await api.beacon($page.params.token!);
      if (beacon.last_point) {
        lastPoint = beacon.last_point;
        trail = [[beacon.last_point.lng, beacon.last_point.lat]];
        elapsed = beacon.last_point.elapsed_sec;
      }
      finished = beacon.status !== 'active';
      if (mapReady) {
        updateMap();
        connect();
      }
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  function connect() {
    if (!beacon || finished || socket) return;
    socket = new WebSocket(`${base()}/api/v1/beacon/${encodeURIComponent($page.params.token!)}/subscribe`);
    socket.onmessage = (event) => {
      const message = JSON.parse(event.data);
      if (message.type === 'point') {
        const next = [message.lng, message.lat] as [number, number];
        if (lastPoint) {
          distance += haversine(lastPoint.lat, lastPoint.lng, message.lat, message.lng);
        }
        lastPoint = {
          lat: message.lat,
          lng: message.lng,
          recorded_at: message.recorded_at,
          elapsed_sec: message.elapsed_sec,
          speed_mps: message.speed_mps
        };
        elapsed = message.elapsed_sec;
        battery = message.battery_level ?? battery;
        trail = [...trail, next];
        updateMap();
      } else if (message.type === 'finished') {
        finished = true;
        socket?.close();
      }
    };
    socket.onclose = () => {
      socket = null;
      if (!finished) reconnect = setTimeout(connect, 5000);
    };
  }

  function base(): string {
    return API_BASE.replace(/^http/, 'ws');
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

  function ready(instance: any) {
    map = instance;
    mapReady = true;
    updateMap();
    if (beacon) connect();
  }

  function updateMap() {
    if (!map || !mapReady || trail.length === 0) return;
    if (trail.length === 1) {
      map.jumpTo({ center: trail[0], zoom: 15 });
      drawEndpoint(map, 'beacon-live', trail[0][0], trail[0][1], '#d9381e');
    } else {
      if (!map.getSource('beacon-trail')) {
        drawRoute(map, 'beacon-trail', trail, { color: '#d9381e', width: 4 });
      } else {
        updateRouteCoordinates(map, 'beacon-trail', trail);
      }
      const source = map.getSource('beacon-live') as any;
      source?.setData({
        type: 'Feature',
        properties: {},
        geometry: { type: 'Point', coordinates: trail[trail.length - 1] }
      });
      if (!source) {
        drawEndpoint(map, 'beacon-live', trail[trail.length - 1][0], trail[trail.length - 1][1], '#d9381e');
      }
      map.easeTo({ center: trail[trail.length - 1], duration: 700 });
    }
  }

  onDestroy(() => {
    if (socket) socket.close();
    if (reconnect) clearTimeout(reconnect);
  });

  $: isRide = beacon?.sport_type === 'ride' || beacon?.sport_type === 'gravel_ride' || beacon?.sport_type === 'mtb';
</script>

<svelte:head>
  <title>Veloce / Live beacon</title>
</svelte:head>

{#if loading}
  <div class="empty"><span class="spinner"></span> Connecting to beacon…</div>
{:else if error && !beacon}
  <div class="empty">
    <p>This beacon is not available. The link may have expired.</p>
    <a class="btn" href="/">Go to Veloce</a>
  </div>
{:else if beacon}
  <div class="beacon-head">
    <div>
      <span class="chip" class:chip-live={!finished}>{finished ? 'Finished' : '● Live'}</span>
      <span class="eyebrow">Live beacon</span>
      <h1>{beacon.athlete.display_name} · {beacon.title}</h1>
      <div class="tiny mono">@{beacon.athlete.username} · {sportLabel(beacon.sport_type)}</div>
    </div>
    <div class="beacon-meta">
      {#if battery != null}
        <span class="chip mono">Battery {Math.round(battery * 100)}%</span>
      {/if}
      <span class="chip mono">{finished ? 'Signal closed' : 'Updating'}</span>
    </div>
  </div>

  <div class="beacon-layout">
    <section class="map-frame">
      <MapCanvas
        center={lastPoint ? [lastPoint.lng, lastPoint.lat] : [6.8694, 45.9237]}
        zoom={15}
        pitch={45}
        heightClass="map-full"
        onready={ready}
      />
      <div class="map-overlay tl">
        <div class="map-legend">
          <span class="live-dot"></span>
          {finished ? 'Beacon closed' : 'Live position'}
        </div>
      </div>
      {#if !finished}
        <div class="map-overlay tr">
          <div class="mono tiny">AUTO REFRESH 5s</div>
        </div>
      {/if}
    </section>

    <aside class="beacon-hud">
      <div class="hud-cell hud-main">
        <div class="eyebrow">Elapsed</div>
        <div class="big mono">{formatDuration(elapsed)}</div>
      </div>
      <div class="hud-cell hud-main">
        <div class="eyebrow">Distance</div>
        <div class="big mono">{formatDistance(distance)}<small>{distance >= 1000 ? 'km' : 'm'}</small></div>
      </div>
      <div class="hud-cell">
        <div class="eyebrow">{isRide ? 'Speed' : 'Pace'}</div>
        <div class="mid mono">
          {lastPoint?.speed_mps != null
            ? isRide
              ? `${formatSpeed(lastPoint.speed_mps)} km/h`
              : `${formatPace(lastPoint.speed_mps)} /km`
            : '—'}
        </div>
      </div>
      <div class="hud-cell">
        <div class="eyebrow">Last fix</div>
        <div class="mid mono">
          {lastPoint ? new Date(lastPoint.recorded_at).toLocaleTimeString() : '—'}
        </div>
      </div>
      <div class="hud-cell wide">
        <div class="eyebrow">Safety note</div>
        <p class="tiny">
          This page is unauthenticated and read-only. The beacon token is random and can be
          revoked by finishing or deleting the activity.
        </p>
      </div>
      {#if finished}
        <div class="hud-cell wide">
          <div class="eyebrow">Final</div>
          <p class="tiny">The athlete has finished. The live stream is closed.</p>
        </div>
      {/if}
    </aside>
  </div>
{/if}

<style>
  .beacon-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 18px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--border);
    margin-bottom: 16px;
  }

  .beacon-head h1 {
    margin: 8px 0 4px;
  }

  .beacon-head .chip {
    margin-right: 8px;
  }

  .beacon-meta {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .beacon-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 14px;
    align-items: start;
  }

  .beacon-hud {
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
    min-height: 84px;
  }

  .hud-cell.wide {
    grid-column: 1 / -1;
  }

  .big {
    font-size: clamp(30px, 3.6vw, 46px);
    font-weight: 500;
    letter-spacing: -0.05em;
    line-height: 1;
    margin-top: 8px;
  }

  .big small {
    font-size: 11px;
    letter-spacing: 0;
    color: var(--ink-secondary);
    margin-left: 2px;
  }

  .mid {
    font-size: 22px;
    font-weight: 500;
    margin-top: 6px;
  }

  .live-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
    display: inline-block;
    animation: pulse 1.4s ease-in-out infinite;
  }

  @keyframes pulse {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.35;
    }
  }

  @media (max-width: 960px) {
    .beacon-layout {
      grid-template-columns: minmax(0, 1fr);
    }

    .beacon-head {
      flex-direction: column;
    }
  }
</style>
