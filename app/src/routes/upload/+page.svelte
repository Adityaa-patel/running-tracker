<script lang="ts">
  import { goto } from '$app/navigation';
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import { session } from '$lib/auth';
  import type { Gear, Sport } from '$lib/types';

  let file: File | null = null;
  let dragOver = false;
  let title = '';
  let sport: Sport = 'run';
  let visibility = 'public';
  let gearId = '';
  let gear: Gear[] = [];
  let busy = false;
  let error = '';
  let mode: 'file' | 'manual' = 'file';

  let manual = {
    title: '',
    start: new Date().toISOString().slice(0, 16),
    hours: 0,
    minutes: 45,
    seconds: 0,
    distanceKm: 8,
    elevation: 120
  };

  const sports: Sport[] = ['run', 'trail_run', 'ride', 'gravel_ride', 'mtb', 'hike', 'walk', 'swim'];

  onMount(async () => {
    if (!$session) return;
    try {
      gear = await api.gear();
      gearId = gear.find((entry) => entry.is_default && !entry.retired)?.id ?? '';
    } catch {
      gear = [];
    }
  });

  function choose(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    file = input.files?.[0] ?? null;
    if (file && !title) title = file.name.replace(/\.[^.]+$/, '').replace(/[-_]/g, ' ');
  }

  function drop(event: DragEvent) {
    event.preventDefault();
    dragOver = false;
    const dropped = event.dataTransfer?.files?.[0];
    if (!dropped) return;
    if (!/\.(gpx|fit)$/i.test(dropped.name)) {
      error = 'Drop a .gpx or .fit file.';
      return;
    }
    file = dropped;
    if (!title) title = dropped.name.replace(/\.[^.]+$/, '').replace(/[-_]/g, ' ');
  }

  async function submitFile() {
    if (!file || busy || !$session) return;
    busy = true;
    error = '';
    const form = new FormData();
    form.set('file', file);
    if (title) form.set('title', title);
    form.set('sport_type', sport);
    form.set('visibility', visibility);
    if (gearId) form.set('gear_id', gearId);
    try {
      const activity = await api.uploadActivity(form);
      await goto(`/activities/${activity.id}`);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function submitManual() {
    if (busy || !$session) return;
    busy = true;
    error = '';
    const elapsed = manual.hours * 3600 + manual.minutes * 60 + manual.seconds;
    try {
      const activity = await api.manualActivity({
        title: manual.title || 'Manual session',
        sport_type: sport,
        visibility,
        start_time: new Date(manual.start).toISOString(),
        elapsed_seconds: elapsed,
        moving_seconds: elapsed,
        distance_meters: manual.distanceKm * 1000,
        elevation_gain_meters: manual.elevation,
        gear_id: gearId || null
      });
      await goto(`/activities/${activity.id}`);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<svelte:head>
  <title>Veloce / Import</title>
</svelte:head>

<div class="page-head">
  <div>
    <div class="eyebrow eyebrow-accent">Ingestion</div>
    <h1>Bring the file.</h1>
    <p>
      The original upload is stored untouched. Processing happens on the server: spike
      rejection, Kalman smoothing, auto-pause, elevation deadband, privacy clipping, splits.
    </p>
  </div>
  <div class="toolbar">
    <button class="btn" class:btn-primary={mode === 'file'} on:click={() => (mode = 'file')}>File</button>
    <button class="btn" class:btn-primary={mode === 'manual'} on:click={() => (mode = 'manual')}>Manual</button>
  </div>
</div>

{#if !$session}
  <div class="empty">
    <p>Sign in to import an activity.</p>
    <a class="btn" href="/login">Sign in</a>
  </div>
{:else}
  <div class="split-left">
    <section class="panel">
      <div class="panel-head"><span class="eyebrow">Shared fields</span></div>
      <div class="panel-body form-grid">
        <label class="field">
          <span>Sport</span>
          <select class="select" bind:value={sport}>
            {#each sports as option}
              <option value={option}>{option.replace('_', ' ')}</option>
            {/each}
          </select>
        </label>

        <label class="field">
          <span>Visibility</span>
          <select class="select" bind:value={visibility}>
            <option value="public">Public</option>
            <option value="followers">Followers</option>
            <option value="private">Private</option>
          </select>
        </label>

        <label class="field">
          <span>Gear</span>
          <select class="select" bind:value={gearId}>
            <option value="">No gear</option>
            {#each gear.filter((item) => !item.retired) as item}
              <option value={item.id}>{item.name} · {item.gear_type}</option>
            {/each}
          </select>
        </label>

        {#if gear.some((item) => item.max_distance_m && item.total_distance_m / item.max_distance_m! > 0.85)}
          <p class="tiny warning">
            One gear item is past 85% of its replacement distance.
          </p>
        {/if}
      </div>
    </section>

    <section class="panel">
      <div class="panel-head">
        <span class="eyebrow">{mode === 'file' ? 'Upload telemetry' : 'Manual workout'}</span>
      </div>

      {#if mode === 'file'}
        <div class="panel-body form-grid">
          <label
            class="dropzone"
            class:over={dragOver}
            on:dragover|preventDefault={() => (dragOver = true)}
            on:dragleave={() => (dragOver = false)}
            on:drop|preventDefault={drop}
          >
            <input class="sr-only" type="file" accept=".gpx,.fit" on:change={choose} />
            {#if file}
              <span class="mono">{file.name}</span>
              <span class="tiny">{(file.size / 1024).toFixed(0)} KB · click to replace</span>
            {:else}
              <span class="mono">DROP .GPX OR .FIT</span>
              <span class="tiny">or click to choose a file</span>
            {/if}
          </label>

          <label class="field">
            <span>Title</span>
            <input class="input" bind:value={title} maxlength="140" placeholder="Morning ridge line" />
          </label>

          <button class="btn btn-primary" on:click={submitFile} disabled={busy || !file}>
            {busy ? 'Processing' : 'Upload and process'}
          </button>
        </div>
      {:else}
        <div class="panel-body form-grid">
          <label class="field">
            <span>Title</span>
            <input class="input" bind:value={manual.title} maxlength="140" placeholder="Treadmill session" />
          </label>

          <label class="field">
            <span>Start</span>
            <input class="input" type="datetime-local" bind:value={manual.start} />
          </label>

          <div class="time-grid">
            <label class="field">
              <span>Hours</span>
              <input class="input" type="number" min="0" max="99" bind:value={manual.hours} />
            </label>
            <label class="field">
              <span>Minutes</span>
              <input class="input" type="number" min="0" max="59" bind:value={manual.minutes} />
            </label>
            <label class="field">
              <span>Seconds</span>
              <input class="input" type="number" min="0" max="59" bind:value={manual.seconds} />
            </label>
          </div>

          <div class="grid grid-2">
            <label class="field">
              <span>Distance (km)</span>
              <input class="input" type="number" min="0" step="0.1" bind:value={manual.distanceKm} />
            </label>
            <label class="field">
              <span>Elevation gain (m)</span>
              <input class="input" type="number" min="0" step="1" bind:value={manual.elevation} />
            </label>
          </div>

          <button class="btn btn-primary" on:click={submitManual} disabled={busy}>
            {busy ? 'Saving' : 'Save manual workout'}
          </button>
        </div>
      {/if}
    </section>
  </div>

  {#if error}
    <div class="empty error-box">
      <p>{error}</p>
    </div>
  {/if}
{/if}

<style>
  .dropzone {
    display: grid;
    place-items: center;
    gap: 6px;
    min-height: 150px;
    border: 1px dashed var(--border-strong);
    background: var(--surface);
    cursor: pointer;
    text-align: center;
    padding: 20px;
  }

  .dropzone:hover,
  .dropzone.over {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  .time-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }

  .warning {
    color: var(--warning);
  }

  .error-box {
    margin-top: 16px;
    border-color: var(--accent);
    color: var(--accent);
  }
</style>
