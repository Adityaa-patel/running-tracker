<script lang="ts">
  import '../app.css';
  import 'maplibre-gl/dist/maplibre-gl.css';
  import { onDestroy, onMount } from 'svelte';
  import { page } from '$app/stores';
  import { initSession, logout, session } from '$lib/auth';
  import { unreadNotifications, refreshUnread } from '$lib/notifications';
  import { startTheme, theme, toggleTheme } from '$lib/theme';

  let booted = false;
  let poll: ReturnType<typeof setInterval> | null = null;
  let lastUserId = '';

  onMount(async () => {
    startTheme();
    await initSession();
    booted = true;
    await refreshUnread();
    poll = setInterval(() => {
      void refreshUnread();
    }, 60_000);
  });

  onDestroy(() => {
    if (poll) clearInterval(poll);
  });

  $: if (booted && $session && $session.user.id !== lastUserId) {
    lastUserId = $session.user.id;
    void refreshUnread();
  }

  $: if (booted && !$session) {
    unreadNotifications.set(0);
  }

  const links = [
    { href: '/', label: 'Feed' },
    { href: '/record', label: 'Record' },
    { href: '/explore', label: 'Segments' },
    { href: '/heatmap', label: 'Heatmap' },
    { href: '/clubs', label: 'Clubs' },
    { href: '/challenges', label: 'Challenges' },
    { href: '/goals', label: 'Goals' },
    { href: '/calendar', label: 'Calendar' },
    { href: '/people', label: 'Athletes' }
  ];

  function active(href: string): boolean {
    const path = $page.url.pathname;
    if (href === '/') return path === '/';
    return path === href || path.startsWith(`${href}/`);
  }

  async function signOut() {
    await logout();
  }
</script>

<div class="shell">
  <a class="skip-link" href="#main">Skip to content</a>
  <header class="topbar">
    <a class="brand" href="/">
      <span class="brand-mark">Veloce</span>
      <span class="brand-sub">Telemetry</span>
    </a>

    <nav class="nav" aria-label="Primary">
      {#each links as link}
        <a
          href={link.href}
          class:active={active(link.href)}
          aria-current={active(link.href) ? 'page' : undefined}
        >{link.label}</a>
      {/each}
    </nav>

    <div class="top-actions">
      <a
        class="icon-btn bell"
        href="/notifications"
        aria-label={$unreadNotifications > 0 ? `Notifications, ${$unreadNotifications} unread` : 'Notifications'}
        title="Notifications"
      >
        <span class="mono">◎</span>
        {#if $unreadNotifications > 0}
          <span class="bell-count mono">{$unreadNotifications > 9 ? '9+' : $unreadNotifications}</span>
        {/if}
      </a>
      <button class="icon-btn" on:click={toggleTheme} aria-label="Toggle color theme" title="Toggle theme">
        <span class="mono">{$theme === 'light' ? '◐' : '◑'}</span>
      </button>

      {#if !booted}
        <span class="spinner" aria-label="Restoring session"></span>
      {:else if $session}
        <a class="btn btn-ghost" href={`/athletes/${$session.user.username}`}>
          {$session.user.username}
        </a>
        <button class="btn btn-ghost" on:click={signOut}>Sign out</button>
      {:else}
        <a class="btn btn-ghost" href="/login">Sign in</a>
      {/if}
    </div>
  </header>

  <main id="main" class="page" tabindex="-1">
    {#if booted}
      <slot />
    {:else}
      <div class="empty"><span class="spinner"></span> Connecting to Veloce…</div>
    {/if}
  </main>

  <footer class="foot">
    <span class="eyebrow">Veloce / activity telemetry</span>
    <span class="tiny mono">PostGIS · Timescale · Martin · MapLibre</span>
  </footer>
</div>

<style>
  .foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 20px;
    border-top: 1px solid var(--border);
    background: var(--surface);
  }

  .bell {
    position: relative;
  }

  .bell-count {
    position: absolute;
    top: -5px;
    right: -5px;
    min-width: 15px;
    height: 15px;
    padding: 0 3px;
    background: var(--accent);
    color: #fff;
    font-size: 9px;
    line-height: 15px;
    text-align: center;
    border-radius: 8px;
  }

  @media (max-width: 760px) {
    .foot {
      flex-direction: column;
      align-items: flex-start;
    }
  }
</style>
