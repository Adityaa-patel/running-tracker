<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import { session } from '$lib/auth';
  import { formatDateTime } from '$lib/format';
  import { markAllRead, refreshUnread, unreadNotifications } from '$lib/notifications';
  import type { Notification } from '$lib/types';

  let items: Notification[] = [];
  let loading = true;
  let error = '';
  let marking = false;
  let deciding = '';

  onMount(load);

  async function load() {
    if (!$session) {
      loading = false;
      return;
    }
    loading = true;
    error = '';
    try {
      const response = await api.notifications(50);
      items = response.items;
      unreadNotifications.set(response.unread);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  async function markRead() {
    if (marking) return;
    marking = true;
    try {
      await markAllRead();
      items = items.map((item) => ({ ...item, read_at: item.read_at ?? new Date().toISOString() }));
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      marking = false;
    }
  }

  function payloadText(item: Notification, key: string): string {
    const value = item.payload?.[key];
    return typeof value === 'string' ? value : '';
  }

  function message(item: Notification): string {
    switch (item.kind) {
      case 'new_follower':
        return `${payloadText(item, 'display_name') || 'Someone'} started following you.`;
      case 'follow_request':
        return `${payloadText(item, 'display_name') || 'Someone'} asked to follow you.`;
      case 'kudos':
        return `${payloadText(item, 'display_name') || 'Someone'} gave kudos to “${payloadText(item, 'title')}”.`;
      case 'comment':
        return `${payloadText(item, 'display_name') || 'Someone'} commented on “${payloadText(item, 'title')}”: ${payloadText(item, 'excerpt')}`;
      case 'kom_lost':
        return 'A segment you held has a new fastest time.';
      default:
        return item.kind.replaceAll('_', ' ');
    }
  }

  function link(item: Notification): string {
    switch (item.kind) {
      case 'new_follower':
      case 'follow_request':
        return `/athletes/${payloadText(item, 'username')}`;
      case 'kudos':
      case 'comment':
        return `/activities/${payloadText(item, 'activity_id')}`;
      case 'kom_lost':
        return `/segments/${payloadText(item, 'segment_id')}`;
      default:
        return '/';
    }
  }

  async function decide(item: Notification, accept: boolean) {
    if (deciding) return;
    const followerId = payloadText(item, 'user_id');
    if (!followerId) return;
    deciding = item.id;
    error = '';
    try {
      if (accept) await api.acceptFollowRequest(followerId);
      else await api.declineFollowRequest(followerId);
      items = items.filter((entry) => entry.id !== item.id);
      await refreshUnread();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      deciding = '';
    }
  }
</script>

<svelte:head>
  <title>Veloce / Notifications</title>
</svelte:head>

<div class="page-head">
  <div>
    <div class="eyebrow eyebrow-accent">Notifications</div>
    <h1>What happened while you were out.</h1>
    <p>Follows, kudos, comments, and segment records. The badge in the header uses the same feed.</p>
  </div>
  {#if $session && $unreadNotifications > 0}
    <button class="btn" on:click={markRead} disabled={marking}>
      {marking ? 'Marking' : `Mark ${$unreadNotifications} read`}
    </button>
  {/if}
</div>

{#if !$session}
  <div class="empty">
    <p>Sign in to see your notifications.</p>
    <a class="btn" href="/login">Sign in</a>
  </div>
{:else if loading}
  <div class="empty"><span class="spinner"></span> Loading notifications…</div>
{:else if error}
  <div class="empty error-box"><p>{error}</p><button class="btn" on:click={load}>Try again</button></div>
{:else if items.length === 0}
  <div class="empty">
    <p>Nothing yet.</p>
    <p class="tiny">Kudos, comments, and new followers will land here.</p>
  </div>
{:else}
  <div class="notification-list">
    {#each items as item (item.id)}
      <div class="notification" class:unread={!item.read_at}>
        <a class="notification-body" href={link(item)}>
          <span class="notification-mark" aria-hidden="true"></span>
          <span class="notification-copy">
            <span class="notification-message">{message(item)}</span>
            <span class="tiny mono">{formatDateTime(item.created_at)}</span>
          </span>
        </a>
        {#if item.kind === 'follow_request'}
          <div class="request-actions">
            <button class="btn btn-ghost" on:click={() => decide(item, true)} disabled={deciding === item.id}>
              Accept
            </button>
            <button class="btn btn-ghost" on:click={() => decide(item, false)} disabled={deciding === item.id}>
              Decline
            </button>
          </div>
        {:else}
          <span class="chip">{item.kind.replaceAll('_', ' ')}</span>
        {/if}
      </div>
    {/each}
  </div>
{/if}

<style>
  .notification-list {
    border: 1px solid var(--border);
    background: var(--surface-raised);
  }

  .notification {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 13px 15px;
    border-bottom: 1px solid var(--border);
  }

  .notification:last-child {
    border-bottom: 0;
  }

  .notification:hover {
    background: var(--surface);
  }

  .notification-body {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: 1;
    min-width: 0;
  }

  .request-actions {
    display: flex;
    gap: 6px;
    flex: 0 0 auto;
  }

  .notification-mark {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: transparent;
    flex: 0 0 auto;
  }

  .notification.unread .notification-mark {
    background: var(--accent);
  }

  .notification-copy {
    display: grid;
    gap: 2px;
  }

  .notification-message {
    font-size: 14px;
  }

  .notification.unread .notification-message {
    font-weight: 600;
  }

  .error-box {
    border-color: var(--accent);
    color: var(--accent);
  }
</style>
