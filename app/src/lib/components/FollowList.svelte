<script lang="ts">
  import { api } from '$lib/api';
  import type { AthleteSummary } from '$lib/types';

  export let username: string;
  export let mode: 'followers' | 'following';

  let people: AthleteSummary[] = [];
  let loading = true;
  let error = '';
  let loadedKey = '';

  $: key = `${username}:${mode}`;
  $: if (key && key !== loadedKey) void load();

  async function load() {
    if (!username) return;
    loadedKey = key;
    loading = true;
    error = '';
    try {
      people = mode === 'followers' ? await api.followers(username) : await api.following(username);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }
</script>

<svelte:head>
  <title>{mode === 'followers' ? 'Followers' : 'Following'} / @{username} / Veloce</title>
</svelte:head>

<div class="page-head">
  <div>
    <div class="eyebrow eyebrow-accent">@{username}</div>
    <h1>{mode === 'followers' ? 'Followers' : 'Following'}</h1>
    <p>
      {mode === 'followers'
        ? 'Athletes who follow this account.'
        : 'Athletes this account follows.'}
    </p>
  </div>
  <a class="btn" href={`/athletes/${username}`}>Back to profile</a>
</div>

{#if loading}
  <div class="empty"><span class="spinner"></span> Loading athletes…</div>
{:else if error}
  <div class="empty error-box"><p>{error}</p><button class="btn" on:click={load}>Try again</button></div>
{:else if people.length === 0}
  <div class="empty">
    <p>No athletes here yet.</p>
    <a class="btn" href="/people">Find people</a>
  </div>
{:else}
  <div class="people">
    {#each people as person (person.id)}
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
{/if}

<style>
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
