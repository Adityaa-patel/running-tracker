<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import { session } from '$lib/auth';
  import { formatKilometres, formatDuration } from '$lib/format';
  import type { Club, ClubLeaderboardEntry } from '$lib/types';

  let clubs: Club[] = [];
  let selected: Club | null = null;
  let leaderboard: ClubLeaderboardEntry[] = [];
  let loading = true;
  let error = '';
  let showCreate = false;
  let newClub = {
    name: '',
    description: '',
    sport_type: 'run',
    city: '',
    is_private: false
  };

  onMount(load);

  async function load() {
    loading = true;
    try {
      clubs = await api.clubs();
    } catch (err) {
      error = String(err);
    } finally {
      loading = false;
    }
  }

  async function join(club: Club) {
    try {
      await api.joinClub(club.id);
      await load();
    } catch (err) {
      error = String(err);
    }
  }

  async function showBoard(club: Club) {
    selected = club;
    leaderboard = [];
    try {
      leaderboard = await api.clubLeaderboard(club.id);
    } catch (err) {
      error = String(err);
    }
  }

  async function createClub() {
    if (!newClub.name.trim()) return;
    try {
      const club = await api.createClub({
        name: newClub.name,
        description: newClub.description || null,
        sport_type: newClub.sport_type,
        city: newClub.city || null,
        is_private: newClub.is_private
      });
      clubs = [club, ...clubs];
      showCreate = false;
      newClub = { name: '', description: '', sport_type: 'run', city: '', is_private: false };
    } catch (err) {
      error = String(err);
    }
  }
</script>

<svelte:head>
  <title>Veloce / Clubs</title>
</svelte:head>

<div class="page-head">
  <div>
    <div class="eyebrow eyebrow-accent">Community</div>
    <h1>Train with people.</h1>
    <p>
      Club leaderboards are calculated from this week's activities. Distance, climbing and
      moving time are aggregated per member.
    </p>
  </div>
  {#if $session}
    <button class="btn btn-primary" on:click={() => (showCreate = !showCreate)}>
      {showCreate ? 'Close' : 'Create club'}
    </button>
  {/if}
</div>

{#if showCreate}
  <section class="panel create">
    <div class="panel-head"><span class="eyebrow">New club</span></div>
    <div class="panel-body form-grid">
      <div class="grid grid-2">
        <label class="field"><span>Name</span><input class="input" bind:value={newClub.name} maxlength="100" /></label>
        <label class="field">
          <span>Sport</span>
          <select class="select" bind:value={newClub.sport_type}>
            <option value="run">Run</option>
            <option value="trail_run">Trail</option>
            <option value="ride">Ride</option>
            <option value="gravel_ride">Gravel</option>
            <option value="mtb">MTB</option>
            <option value="hike">Hike</option>
            <option value="walk">Walk</option>
            <option value="swim">Swim</option>
          </select>
        </label>
      </div>
      <label class="field"><span>Description</span><textarea class="textarea" bind:value={newClub.description}></textarea></label>
      <div class="grid grid-2">
        <label class="field"><span>City</span><input class="input" bind:value={newClub.city} /></label>
        <label class="switch">
          <input type="checkbox" bind:checked={newClub.is_private} />
          <span class="mono">Private club</span>
        </label>
      </div>
      <button class="btn btn-primary" on:click={createClub}>Create club</button>
    </div>
  </section>
{/if}

{#if error}
  <div class="empty error-box"><p>{error}</p></div>
{/if}

<div class="club-layout">
  <section class="grid grid-2">
    {#if loading}
      <div class="empty"><span class="spinner"></span> Loading clubs…</div>
    {:else if clubs.length === 0}
      <div class="empty">No clubs yet.</div>
    {:else}
      {#each clubs as club (club.id)}
        <article class="panel club">
          <div class="club-top">
            <div>
              <div class="eyebrow">{club.sport_type?.replace('_', ' ') ?? 'Multi-sport'} · {club.city ?? 'Everywhere'}</div>
              <h2>{club.name}</h2>
            </div>
            {#if club.is_private}<span class="tag">Private</span>{/if}
          </div>
          {#if club.description}<p class="tiny">{club.description}</p>{/if}
          <div class="club-meta">
            <span class="mono tiny">{club.member_count} members</span>
            {#if club.is_member}
              <span class="chip">Member</span>
            {:else if $session}
              <button class="btn" on:click={() => join(club)}>Join</button>
            {/if}
            <button class="btn btn-ghost" on:click={() => showBoard(club)}>Leaderboard</button>
          </div>
        </article>
      {/each}
    {/if}
  </section>

  <aside class="panel board">
    <div class="panel-head">
      <span class="eyebrow">{selected ? selected.name : 'Club board'}</span>
      {#if selected}<span class="mono tiny">This week</span>{/if}
    </div>
    {#if !selected}
      <div class="panel-body tiny">Pick a club to load its weekly board.</div>
    {:else if leaderboard.length === 0}
      <div class="panel-body tiny">No qualifying activities this week.</div>
    {:else}
      <table class="table">
        <thead>
          <tr><th>#</th><th>Athlete</th><th>Distance</th><th>Vert</th><th>Moving</th></tr>
        </thead>
        <tbody>
          {#each leaderboard as entry}
            <tr>
              <td class="mono">{entry.rank}</td>
              <td><a href={`/athletes/${entry.username}`}>{entry.display_name}</a></td>
              <td class="mono">{formatKilometres(entry.distance_meters)} km</td>
              <td class="mono">{Math.round(entry.elevation_gain_meters)} m</td>
              <td class="mono">{formatDuration(entry.moving_seconds)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </aside>
</div>

<style>
  .club-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 420px;
    gap: 14px;
    align-items: start;
    margin-top: 14px;
  }

  .create {
    margin-bottom: 14px;
  }

  .club {
    padding: 16px;
    display: grid;
    gap: 10px;
  }

  .club-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }

  .club-top h2 {
    margin-top: 4px;
  }

  .club-meta {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .switch {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-top: 20px;
  }

  .switch input {
    accent-color: var(--accent);
  }

  .switch span {
    font-size: 10px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--ink-secondary);
  }

  .board {
    position: sticky;
    top: 76px;
  }

  .error-box {
    border-color: var(--accent);
    color: var(--accent);
    margin-bottom: 12px;
  }

  @media (max-width: 1000px) {
    .club-layout {
      grid-template-columns: minmax(0, 1fr);
    }

    .board {
      position: static;
    }
  }
</style>
