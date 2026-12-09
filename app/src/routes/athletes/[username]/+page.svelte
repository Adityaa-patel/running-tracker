<script lang="ts">
  import { page } from '$app/stores';
  import { api } from '$lib/api';
  import { session } from '$lib/auth';
  import { formatKilometres, formatDuration, formatPace } from '$lib/format';  import type { ProfileResponse } from '$lib/types';
  import TrainingLog from '$lib/components/TrainingLog.svelte';
  import ActivityCard from '$lib/components/ActivityCard.svelte';

  let profile: ProfileResponse | null = null;
  let loading = true;
  let error = '';
  let loadedUsername = '';
  let followBusy = false;
  let requested = false;

  $: username = $page.params.username ?? '';
  $: if (username && username !== loadedUsername) void load();

  async function load() {
    if (!username) return;
    loadedUsername = username;
    loading = true;
    error = '';
    try {
      profile = await api.profile(username);
      requested = false;
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  async function toggleFollow() {
    if (!profile || !$session || followBusy) return;
    followBusy = true;
    const following = profile.follow.is_following;
    try {
      if (following) {
        await api.unfollow(profile.user.id);
        requested = false;
        profile = {
          ...profile,
          follow: {
            ...profile.follow,
            is_following: false,
            followers: Math.max(0, profile.follow.followers - 1)
          }
        };
      } else {
        const result = await api.follow(profile.user.id);
        requested = result.status === 'pending';
        profile = {
          ...profile,
          follow: {
            ...profile.follow,
            is_following: result.status === 'accepted',
            followers:
              result.status === 'accepted'
                ? profile.follow.followers + 1
                : profile.follow.followers
          }
        };
      }
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      followBusy = false;
    }
  }

  $: isSelf = $session?.user.username === profile?.user.username;

  function effortLabel(distance: number): string {
    if (distance === 1000) return '1 km';
    if (distance === 5000) return '5 km';
    if (distance === 10000) return '10 km';
    if (distance === 21097.5) return 'Half';
    if (distance === 42195) return 'Marathon';
    return `${(distance / 1000).toFixed(1)} km`;
  }
</script>

<svelte:head>
  <title>{profile ? `${profile.user.display_name} / Veloce` : 'Veloce / Athlete'}</title>
</svelte:head>

{#if loading && !profile}
  <div class="empty"><span class="spinner"></span> Loading athlete…</div>
{:else if error && !profile}
  <div class="empty"><p>{error}</p><a class="btn" href="/">Back to feed</a></div>
{:else if profile}
  <section class="profile-head">
    {#if profile.user.avatar_url}
      <img class="avatar avatar-lg" src={profile.user.avatar_url} alt="" />
    {:else}
      <span class="avatar avatar-lg avatar-fallback mono">
        {profile.user.display_name.split(' ').map((part) => part[0]).slice(0, 2).join('')}
      </span>
    {/if}

    <div class="profile-copy">
      <div class="eyebrow">Athlete</div>
      <h1>{profile.user.display_name}</h1>
      <div class="tiny mono">@{profile.user.username}
        {#if profile.user.city} · {profile.user.city}{/if}
        {#if profile.user.country} · {profile.user.country}{/if}
      </div>
      {#if profile.user.bio}<p>{profile.user.bio}</p>{/if}
    </div>

    <div class="profile-actions">
      {#if isSelf}
        <a class="btn" href="/settings">Edit athlete</a>
      {:else if $session}
        <button
          class="btn"
          class:btn-primary={!profile.follow.is_following && !requested}
          on:click={toggleFollow}
          disabled={followBusy || requested}
        >
          {requested ? 'Requested' : profile.follow.is_following ? 'Unfollow' : 'Follow'}
        </button>
      {:else}
        <a class="btn" href="/login">Sign in to follow</a>
      {/if}
      <span class="tiny mono">
        <a href={`/athletes/${profile.user.username}/followers`}>{profile.follow.followers} followers</a>
        · <a href={`/athletes/${profile.user.username}/following`}>{profile.follow.following} following</a>
      </span>
    </div>
  </section>

  <div class="stat-grid profile-stats">
    <div class="stat">
      <div class="eyebrow">Activities</div>
      <div class="metric-value">{profile.stats.activity_count}</div>
    </div>
    <div class="stat">
      <div class="eyebrow">Distance</div>
      <div class="metric-value">{formatKilometres(profile.stats.distance_meters)}<small>km</small></div>
    </div>
    <div class="stat">
      <div class="eyebrow">Elevation</div>
      <div class="metric-value">{Math.round(profile.stats.elevation_gain_meters).toLocaleString()}<small>m</small></div>
    </div>
    <div class="stat">
      <div class="eyebrow">Moving</div>
      <div class="metric-value">{formatDuration(profile.stats.moving_seconds)}</div>
    </div>
  </div>

  <div class="profile-lower">
    <section class="panel">
      <div class="panel-head"><span class="eyebrow">Training log · 52 weeks</span></div>
      <div class="panel-body">
        <TrainingLog weeks={profile.training_log} />
      </div>
    </section>

    <section class="panel">
      <div class="panel-head"><span class="eyebrow">Gear</span></div>
      {#if profile.gear.length === 0}
        <div class="panel-body tiny">
          {isSelf ? 'No gear yet.' : 'Gear is visible only to the athlete.'}
          {#if isSelf}<a class="accent" href="/settings"> Add gear</a>{/if}
        </div>
      {:else}
        <div class="gear-list">
          {#each profile.gear as item}
            <div class="gear">
              <div class="gear-head">
                <strong>{item.name}</strong>
                <span class="tag">{item.gear_type}</span>
              </div>
              <div class="tiny mono">
                {formatKilometres(item.total_distance_m)} km
                {#if item.max_distance_m} / {formatKilometres(item.max_distance_m)} km{/if}
              </div>
              {#if item.max_distance_m}
                <div class="progress">
                  <span style={`width:${Math.min(100, (item.total_distance_m / item.max_distance_m) * 100)}%`}></span>
                </div>
              {/if}
              {#if item.retired}<span class="tiny">Retired</span>{/if}
            </div>
          {/each}
        </div>
      {/if}
    </section>
  </div>

  <section class="panel records">
    <div class="panel-head">
      <span class="eyebrow">Personal bests</span>
      <span class="mono tiny">{profile.records.length}</span>
    </div>
    {#if profile.records.length === 0}
      <div class="panel-body tiny">
        No distance best efforts yet. Activities shorter than 1 km do not produce one.
      </div>
    {:else}
      <div class="record-grid">
        {#each profile.records as record}
          <a class="record" href={`/activities/${record.activity_id}`}>
            <span class="eyebrow">{effortLabel(record.distance_meters)}</span>
            <span class="metric-value">{formatDuration(record.elapsed_seconds)}</span>
            <span class="tiny mono">
              {formatPace(record.distance_meters / record.elapsed_seconds)} /km · {record.title}
            </span>
          </a>
        {/each}
      </div>
    {/if}
  </section>

  <section class="recent">
    <div class="section-head">
      <span class="eyebrow">Recent activities</span>
      <span class="mono tiny">{profile.recent.length}</span>
    </div>    {#if profile.recent.length === 0}
      <div class="empty tiny">Nothing visible yet.</div>
    {:else}
      <div class="feed">
        {#each profile.recent as item (item.id)}
          <ActivityCard {item} />
        {/each}
      </div>
    {/if}
  </section>

  {#if error}
    <div class="empty error-box"><p>{error}</p></div>
  {/if}
{/if}

<style>
  .profile-head {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    gap: 20px;
    align-items: center;
    padding-bottom: 20px;
    border-bottom: 1px solid var(--border);
    margin-bottom: 18px;
  }

  .avatar-fallback {
    display: grid;
    place-items: center;
    font-size: 18px;
    background: var(--surface);
    color: var(--ink-secondary);
  }

  .profile-copy {
    display: grid;
    gap: 5px;
  }

  .profile-copy p {
    color: var(--ink-secondary);
    max-width: 72ch;
    margin-top: 4px;
  }

  .profile-actions {
    display: grid;
    justify-items: end;
    gap: 8px;
  }

  .profile-stats {
    grid-template-columns: repeat(4, minmax(0, 1fr));
    margin-bottom: 18px;
  }

  .profile-lower {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(320px, 0.6fr);
    gap: 14px;
    align-items: start;
    margin-bottom: 24px;
  }

  .gear-list {
    display: grid;
    gap: 0;
  }

  .gear {
    display: grid;
    gap: 6px;
    padding: 12px 14px;
    border-bottom: 1px solid var(--border);
  }

  .gear:last-child {
    border-bottom: 0;
  }

  .gear-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 10px;
  }

  .records {
    margin-bottom: 24px;
  }

  .record-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
    border-top: 1px solid var(--border);
  }

  .record {
    display: grid;
    gap: 4px;
    padding: 12px 13px;
    border-right: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
  }

  .record:last-child {
    border-right: 0;
  }

  .record:hover {
    background: var(--accent-soft);
  }

  .record .metric-value {
    font-size: 22px;
  }

  .record .tiny {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .feed {
    display: grid;
    gap: 14px;
  }

  .accent {
    color: var(--accent);
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .error-box {
    border-color: var(--accent);
    color: var(--accent);
  }

  @media (max-width: 980px) {
    .profile-head {
      grid-template-columns: auto minmax(0, 1fr);
    }

    .profile-actions {
      grid-column: 1 / -1;
      justify-items: start;
    }

    .profile-stats {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }

    .profile-lower {
      grid-template-columns: minmax(0, 1fr);
    }

    .record-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
