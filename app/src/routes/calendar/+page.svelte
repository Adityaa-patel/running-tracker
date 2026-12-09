<script lang="ts">
  import { api } from '$lib/api';
  import { session } from '$lib/auth';
  import { formatDuration, formatKilometres, sportLabel } from '$lib/format';
  import type { CalendarActivity } from '$lib/types';

  let view = new Date(new Date().getFullYear(), new Date().getMonth(), 1);
  let activities: CalendarActivity[] = [];
  let loading = true;
  let error = '';
  let loadedKey = '';

  $: year = view.getFullYear();
  $: month = view.getMonth() + 1;
  $: key = `${year}-${month}`;
  $: if ($session && key !== loadedKey) void load();
  $: days = buildDays(view);
  $: byDay = groupByDay(activities);
  $: totals = monthTotals(activities);

  async function load() {
    loadedKey = key;
    loading = true;
    error = '';
    try {
      activities = await api.calendar(year, month);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  function shift(delta: number) {
    view = new Date(year, month - 1 + delta, 1);
  }

  function buildDays(firstOfMonth: Date): Date[] {
    const first = new Date(firstOfMonth.getFullYear(), firstOfMonth.getMonth(), 1);
    const offset = (first.getDay() + 6) % 7;
    const start = new Date(first.getFullYear(), first.getMonth(), 1 - offset);
    return Array.from({ length: 42 }, (_, index) => {
      return new Date(start.getFullYear(), start.getMonth(), start.getDate() + index);
    });
  }

  function dayKey(date: Date): string {
    return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
  }

  function groupByDay(rows: CalendarActivity[]): Record<string, CalendarActivity[]> {
    const grouped: Record<string, CalendarActivity[]> = {};
    for (const row of rows) {
      const date = new Date(row.start_time);
      const key = dayKey(date);
      (grouped[key] ??= []).push(row);
    }
    return grouped;
  }

  function monthTotals(rows: CalendarActivity[]) {
    return rows.reduce(
      (sum, row) => {
        sum.distance += row.distance_meters;
        sum.moving += row.moving_seconds;
        sum.elevation += row.elevation_gain_meters;
        sum.count += 1;
        return sum;
      },
      { distance: 0, moving: 0, elevation: 0, count: 0 }
    );
  }

  function isCurrentMonth(date: Date): boolean {
    return date.getMonth() === view.getMonth() && date.getFullYear() === view.getFullYear();
  }

  function isToday(date: Date): boolean {
    const now = new Date();
    return date.toDateString() === now.toDateString();
  }
</script>

<svelte:head>
  <title>Veloce / Calendar</title>
</svelte:head>

<div class="page-head">
  <div>
    <div class="eyebrow eyebrow-accent">Calendar</div>
    <h1>Every day you moved.</h1>
    <p>Activities are grouped by local start date. The totals cover the month currently on screen.</p>
  </div>
  <div class="toolbar">
    <button class="btn" on:click={() => shift(-1)} aria-label="Previous month">←</button>
    <span class="month-label mono">{view.toLocaleDateString(undefined, { month: 'long', year: 'numeric' })}</span>
    <button class="btn" on:click={() => shift(1)} aria-label="Next month">→</button>
  </div>
</div>

{#if !$session}
  <div class="empty"><p>Sign in to see your calendar.</p><a class="btn" href="/login">Sign in</a></div>
{:else}
  <div class="stat-grid calendar-stats">
    <div class="stat">
      <div class="eyebrow">Activities</div>
      <div class="metric-value">{totals.count}</div>
    </div>
    <div class="stat">
      <div class="eyebrow">Distance</div>
      <div class="metric-value">{formatKilometres(totals.distance)}<small>km</small></div>
    </div>
    <div class="stat">
      <div class="eyebrow">Elevation</div>
      <div class="metric-value">{Math.round(totals.elevation).toLocaleString()}<small>m</small></div>
    </div>
    <div class="stat">
      <div class="eyebrow">Moving</div>
      <div class="metric-value">{formatDuration(totals.moving)}</div>
    </div>
  </div>

  {#if error}
    <div class="empty error-box"><p>{error}</p><button class="btn" on:click={load}>Try again</button></div>
  {/if}

  <div class="calendar">
    {#each ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'] as weekday}
      <div class="weekday eyebrow">{weekday}</div>
    {/each}
    {#each days as day}
      {@const entries = byDay[dayKey(day)] ?? []}
      <div
        class="day"
        class:outside={!isCurrentMonth(day)}
        class:today={isToday(day)}
        class:filled={entries.length > 0}
      >
        <div class="day-number mono">{day.getDate()}</div>
        {#if entries.length > 0}
          <div class="day-distance mono">{formatKilometres(entries.reduce((sum, entry) => sum + entry.distance_meters, 0))} km</div>
          <div class="day-items">
            {#each entries.slice(0, 2) as entry (entry.id)}
              <a class="day-item" href={`/activities/${entry.id}`} title={entry.title}>
                <span class={`sport-dot ${entry.sport_type}`}></span>
                {entry.title}
              </a>
            {/each}
            {#if entries.length > 2}
              <span class="tiny">+{entries.length - 2} more</span>
            {/if}
          </div>
        {/if}
      </div>
    {/each}
  </div>

  {#if loading}
    <div class="empty"><span class="spinner"></span> Loading month…</div>
  {/if}
{/if}

<style>
  .month-label {
    min-width: 160px;
    text-align: center;
    font-size: 12px;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }

  .calendar-stats {
    grid-template-columns: repeat(4, minmax(0, 1fr));
    margin-bottom: 14px;
  }

  .calendar {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    border-top: 1px solid var(--border);
    border-left: 1px solid var(--border);
    background: var(--surface-raised);
  }

  .weekday {
    padding: 8px 10px;
    border-right: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
    background: var(--surface);
  }

  .day {
    min-height: 126px;
    padding: 8px;
    border-right: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 4px;
    background: var(--surface-raised);
  }

  .day.outside {
    background: var(--canvas);
    opacity: 0.55;
  }

  .day.today {
    box-shadow: inset 0 0 0 2px var(--accent);
  }

  .day.filled {
    background: var(--surface);
  }

  .day-number {
    font-size: 12px;
    color: var(--ink-secondary);
  }

  .day.today .day-number {
    color: var(--accent);
    font-weight: 600;
  }

  .day-distance {
    font-size: 11px;
    color: var(--accent);
  }

  .day-items {
    display: grid;
    gap: 2px;
    min-width: 0;
  }

  .day-item {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 10px;
    line-height: 1.3;
    color: var(--ink-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .day-item:hover {
    color: var(--accent);
  }

  .sport-dot {
    width: 5px;
    height: 5px;
    flex: 0 0 auto;
    background: var(--ink-muted);
  }

  .sport-dot.run,
  .sport-dot.trail_run {
    background: var(--accent);
  }

  .sport-dot.ride,
  .sport-dot.gravel_ride,
  .sport-dot.mtb {
    background: var(--warning);
  }

  .error-box {
    border-color: var(--accent);
    color: var(--accent);
    margin-bottom: 12px;
  }

  @media (max-width: 900px) {
    .calendar {
      overflow-x: auto;
      grid-template-columns: repeat(7, minmax(110px, 1fr));
    }

    .calendar-stats {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
