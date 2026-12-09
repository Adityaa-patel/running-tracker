<script lang="ts">
  import { api } from '$lib/api';
  import type { AthleteSummary } from '$lib/types';

  let query = '';
  let results: AthleteSummary[] = [];
  let loading = false;
  let searched = false;
  let error = '';

  async function search() {
    const term = query.trim();
    if (term.length < 2) {
      results = [];
      searched = false;
      return;
    }
    loading = true;
    searched = true;
    error = '';
    try {
      results = await api.searchAthletes(term);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }
</script>

<svelte:head>
  <title>Veloce / Find athletes</title>
</svelte:head>

<div class="page-head">
  <div>
    <div class="eyebrow eyebrow-accent">Athletes</div>
    <h1>Find your people.</h1>
    <p>Search by username or display name, then open a profile to follow.</p>
  </div>
</div>

<form class="search" on:submit|preventDefault={search}>
  <input
    class="input"
    bind:value={query}
    placeholder="Search athletes"
    aria-label="Search athletes"
    autocomplete="off"
  />
  <button class="btn btn-primary" type="submit" disabled={loading || query.trim().length < 2}>
    {loading ? 'Searching' : 'Search'}
  </button>
</form>

{#if error}
  <div class="empty error-box"><p>{error}</p></div>
{:else if loading}
  <div class="empty"><span class="spinner"></span> Searching…</div>
{:else if searched && results.length === 0}
  <div class="empty"><p>No athletes found for “{query.trim()}”.</p></div>
{:else if results.length > 0}
  <div class="people">
    {#each results as person (person.id)}
      <a class="person" href={`/athletes/${person.username}`}>
        {#if person.avatar_url}
          <img class="avatar" src={person.avatar_url} alt="" />
        {:else}
          <span class="avatar avatar-fallback mono">{person.display_name.slice(0, 2).toUpperCase()}</span>
        {/if}
        <span class="person-copy">
          <strong>{person.display_name}</strong>
          <span class="tiny mono">@{person.username}{person.city ? ` · ${person.city}` : ''}</span>
        </span>
        <span class="tiny mono">{person.country ?? ''}</span>
      </a>
    {/each}
  </div>
{:else}
  <div class="empty">
    <p>Type at least two characters.</p>
    <p class="tiny">Try a username from a club leaderboard or an activity card.</p>
  </div>
{/if}

<style>
  .search {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 10px;
    max-width: 680px;
    margin-bottom: 18px;
  }

  .people {
    border: 1px solid var(--border);
    background: var(--surface-raised);
  }

  .person {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 10px 13px;
    border-bottom: 1px solid var(--border);
  }

  .person:last-child {
    border-bottom: 0;
  }

  .person:hover {
    background: var(--surface);
  }

  .avatar-fallback {
    display: grid;
    place-items: center;
    background: var(--surface);
    color: var(--ink-secondary);
    font-size: 10px;
  }

  .person-copy {
    display: grid;
    gap: 2px;
    flex: 1;
    min-width: 0;
  }

  .person-copy strong {
    font-size: 13px;
    font-weight: 600;
  }

  .error-box {
    border-color: var(--accent);
    color: var(--accent);
  }
</style>
