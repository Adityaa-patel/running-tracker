<script lang="ts">
  import { session } from '$lib/auth';
  import { formatDate, formatDistance, formatDuration, paceLabel, paceValue, sportLabel } from '$lib/format';
  import type { FeedItem } from '$lib/types';
  import { api } from '$lib/api';
  import RoutePreview from './RoutePreview.svelte';
  import KudosButton from './KudosButton.svelte';
  import CommentThread from './CommentThread.svelte';

  export let item: FeedItem;
  export let onkudos: ((count: number, has: boolean) => void) | null = null;

  let showComments = false;

  async function toggleKudos() {
    if (!$session) return;
    const previous = item.has_kudos;
    item = {
      ...item,
      has_kudos: !previous,
      kudos_count: item.kudos_count + (previous ? -1 : 1)
    };
    try {
      const result = previous ? await api.removeKudos(item.id) : await api.addKudos(item.id);
      item = { ...item, kudos_count: result.kudos_count, has_kudos: result.has_kudos };
      onkudos?.(result.kudos_count, result.has_kudos);
    } catch {
      item = {
        ...item,
        has_kudos: previous,
        kudos_count: item.kudos_count + (previous ? 1 : -1)
      };
    }
  }
</script>

<article class="activity">
  <header class="activity-head">
    <a class="athlete" href={`/athletes/${item.athlete_username}`}>
      {#if item.athlete_avatar_url}
        <img class="avatar" src={item.athlete_avatar_url} alt="" />
      {:else}
        <span class="avatar avatar-fallback mono">{item.athlete_display_name.slice(0, 2).toUpperCase()}</span>
      {/if}
      <span>
        <strong>{item.athlete_display_name}</strong>
        <span class="tiny">@{item.athlete_username}</span>
      </span>
    </a>
    <div class="activity-meta">
      <span class="chip">{sportLabel(item.sport_type)}</span>
      <span class="tiny mono">{formatDate(item.start_time)}</span>
    </div>
  </header>

  <div class="activity-title">
    <a href={`/activities/${item.id}`}><h2>{item.title}</h2></a>
    {#if item.visibility !== 'public'}
      <span class="tag">{item.visibility}</span>
    {/if}
  </div>

  <div class="activity-grid">
    <div class="activity-route">
      <a href={`/activities/${item.id}`} aria-label={`Open ${item.title}`}>
        <RoutePreview polyline={item.encoded_polyline} height={132} />
      </a>
    </div>
    <div class="stat-grid activity-stats">
      <div class="stat">
        <div class="eyebrow">Distance</div>
        <div class="metric-value">{formatDistance(item.distance_meters)}<small>{item.distance_meters >= 1000 ? 'km' : 'm'}</small></div>
      </div>
      <div class="stat">
        <div class="eyebrow">Moving</div>
        <div class="metric-value">{formatDuration(item.moving_seconds)}</div>
      </div>
      <div class="stat">
        <div class="eyebrow">Elev gain</div>
        <div class="metric-value">{Math.round(item.elevation_gain_meters)}<small>m</small></div>
      </div>
      <div class="stat">
        <div class="eyebrow">Avg {paceLabel(item.sport_type)}</div>
        <div class="metric-value">{paceValue(item.sport_type, item.avg_speed_mps)}</div>
      </div>
    </div>
  </div>

  {#if item.description}
    <p class="description">{item.description}</p>
  {/if}

  <footer class="activity-actions">
    <KudosButton
      count={item.kudos_count}
      active={item.has_kudos}
      disabled={!$session}
      onclick={toggleKudos}
    />
    <button class="btn btn-ghost" on:click={() => (showComments = !showComments)}>
      Comments <span class="mono">{item.comment_count}</span>
    </button>
    {#if item.relative_effort}
      <span class="chip">RE {item.relative_effort}</span>
    {/if}
    <a class="btn btn-ghost" href={`/activities/${item.id}`}>Inspect</a>
  </footer>

  {#if showComments}
    <CommentThread
      activityId={item.id}
      oncount={(count) => (item = { ...item, comment_count: count })}
    />
  {/if}
</article>

<style>
  .activity {
    background: var(--surface-raised);
    border: 1px solid var(--border);
    border-radius: 2px;
  }

  .activity-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 12px 14px;
    border-bottom: 1px solid var(--border);
  }

  .athlete {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
  }

  .athlete span {
    display: grid;
    line-height: 1.2;
  }

  .athlete strong {
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .avatar-fallback {
    display: grid;
    place-items: center;
    font-size: 10px;
    color: var(--ink-secondary);
    background: var(--surface);
  }

  .activity-meta {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: 0 0 auto;
  }

  .activity-title {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 14px 10px;
  }

  .activity-title h2 {
    font-size: clamp(19px, 2vw, 26px);
  }

  .activity-title a:hover h2 {
    color: var(--accent);
  }

  .activity-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr);
    gap: 12px;
    padding: 0 14px;
  }

  .activity-stats {
    border: 0;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0;
    border-top: 1px solid var(--border);
    border-left: 1px solid var(--border);
  }

  .activity-stats .stat {
    padding: 10px 12px;
    min-height: 66px;
  }

  .activity-stats .metric-value {
    font-size: clamp(20px, 2vw, 28px);
  }

  .description {
    padding: 12px 14px 0;
    color: var(--ink-secondary);
    font-size: 14px;
  }

  .activity-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 14px;
    margin-top: 12px;
    border-top: 1px solid var(--border);
  }

  .activity-actions .btn:last-child {
    margin-left: auto;
  }

  @media (max-width: 760px) {
    .activity-grid {
      grid-template-columns: minmax(0, 1fr);
    }

    .activity-head {
      align-items: flex-start;
      flex-direction: column;
      gap: 8px;
    }
  }
</style>
