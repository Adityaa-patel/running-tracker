<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import { session } from '$lib/auth';
  import { formatDate, metricValue } from '$lib/format';
  import type { Challenge } from '$lib/types';

  let challenges: Challenge[] = [];
  let loading = true;
  let error = '';

  onMount(load);

  async function load() {
    loading = true;
    try {
      challenges = await api.challenges();
    } catch (err) {
      error = String(err);
    } finally {
      loading = false;
    }
  }

  async function join(challenge: Challenge) {
    try {
      await api.joinChallenge(challenge.id);
      await load();
    } catch (err) {
      error = String(err);
    }
  }
</script>

<svelte:head>
  <title>Veloce / Challenges</title>
</svelte:head>

<div class="page-head">
  <div>
    <div class="eyebrow eyebrow-accent">Challenges</div>
    <h1>Pick a target.</h1>
    <p>
      Progress updates whenever an activity is ingested: distance, climbing, or moving time,
      filtered by sport and date window.
    </p>
  </div>
</div>

{#if error}
  <div class="empty error-box"><p>{error}</p></div>
{/if}

{#if loading}
  <div class="empty"><span class="spinner"></span> Loading challenges…</div>
{:else if challenges.length === 0}
  <div class="empty">No challenges are open yet.</div>
{:else}
  <div class="grid grid-2">
    {#each challenges as challenge (challenge.id)}
      {@const value = metricValue(challenge)}
      {@const progress = Math.min(100, (value.current / value.target) * 100)}
      <article class="panel challenge">
        <div class="challenge-head">
          <div>
            <div class="eyebrow">
              {challenge.sport_type?.replace('_', ' ') ?? 'Any sport'} · {challenge.metric.replace('_', ' ')}
            </div>
            <h2>{challenge.title}</h2>
          </div>
          {#if challenge.completed_at}
            <span class="chip">Complete</span>
          {/if}
        </div>

        {#if challenge.description}<p class="tiny">{challenge.description}</p>{/if}

        <div class="challenge-dates tiny mono">
          {formatDate(challenge.starts_at)} → {formatDate(challenge.ends_at)} · {challenge.participant_count} joined
        </div>

        <div class="progress-row">
          <div class="progress"><span style={`width:${progress}%`}></span></div>
          <span class="mono tiny">
            {value.current.toFixed(value.unit === 'm' ? 0 : 1)} / {value.target.toFixed(value.unit === 'm' ? 0 : 1)} {value.unit}
          </span>
        </div>

        <div class="challenge-actions">
          {#if challenge.joined}
            <span class="chip">Joined</span>
          {:else if $session}
            <button class="btn" on:click={() => join(challenge)}>Join challenge</button>
          {:else}
            <a class="btn" href="/login">Sign in to join</a>
          {/if}
          <span class="mono tiny">{progress.toFixed(0)}%</span>
        </div>
      </article>
    {/each}
  </div>
{/if}

<style>
  .challenge {
    padding: 16px;
    display: grid;
    gap: 12px;
  }

  .challenge-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }

  .challenge-head h2 {
    margin-top: 4px;
  }

  .challenge-dates {
    padding-top: 8px;
    border-top: 1px solid var(--border);
    color: var(--ink-secondary);
  }

  .progress-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
  }

  .challenge-actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-top: 2px;
  }

  .error-box {
    border-color: var(--accent);
    color: var(--accent);
  }
</style>
