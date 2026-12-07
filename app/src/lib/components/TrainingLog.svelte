<script lang="ts">
  import type { TrainingWeek } from '$lib/types';
  import { formatDuration, formatKilometres, sportLabel } from '$lib/format';

  export let weeks: TrainingWeek[] = [];

  $: maxDistance = Math.max(...weeks.map((week) => week.distance_meters), 1);
  $: totalDistance = weeks.reduce((sum, week) => sum + week.distance_meters, 0);
  $: totalElevation = weeks.reduce((sum, week) => sum + week.elevation_gain_meters, 0);
  $: totalMoving = weeks.reduce((sum, week) => sum + week.moving_seconds, 0);
  $: sports = weekSports(weeks);

  function intensity(distance: number): number {
    if (distance <= 0) return 0;
    return Math.min(1, distance / maxDistance);
  }

  function weekSports(rows: TrainingWeek[]): { sport: string; metres: number }[] {
    const totals: Record<string, number> = {};
    for (const row of rows) {
      for (const [sport, metres] of Object.entries(row.sports ?? {})) {
        totals[sport] = (totals[sport] ?? 0) + Number(metres);
      }
    }
    return Object.entries(totals)
      .map(([sport, metres]) => ({ sport, metres }))
      .sort((a, b) => b.metres - a.metres);
  }

  function barLabel(week: TrainingWeek): string {
    return `${new Date(week.week_start).toLocaleDateString(undefined, {
      day: 'numeric',
      month: 'short'
    })} · ${formatKilometres(week.distance_meters)} km · ${Math.round(week.elevation_gain_meters)} m`;
  }
</script>

<div class="training">
  <div class="summary">
    <div>
      <div class="eyebrow">52 week distance</div>
      <div class="metric-value">{formatKilometres(totalDistance)}<small>km</small></div>
    </div>
    <div>
      <div class="eyebrow">Elevation</div>
      <div class="metric-value">{Math.round(totalElevation).toLocaleString()}<small>m</small></div>
    </div>
    <div>
      <div class="eyebrow">Moving</div>
      <div class="metric-value">{formatDuration(totalMoving)}</div>
    </div>
  </div>

  <div class="matrix" aria-label="Weekly training volume, last 52 weeks">
    {#each weeks as week}
      <div
        class="week"
        title={barLabel(week)}
        style={`--intensity:${intensity(week.distance_meters).toFixed(3)}`}
      >
        <span class="bar" style={`height:${Math.max(4, intensity(week.distance_meters) * 100)}%`}></span>
        {#if week.active_days > 0}
          <span class="days" style={`opacity:${0.25 + (week.active_days / 7) * 0.75}`}></span>
        {/if}
      </div>
    {/each}
  </div>

  {#if sports.length}
    <div class="sports">
      {#each sports.slice(0, 5) as entry}
        <div class="sport-row">
          <span class="eyebrow">{sportLabel(entry.sport as any)}</span>
          <div class="progress"><span style={`width:${(entry.metres / totalDistance) * 100}%`}></span></div>
          <span class="mono tiny">{formatKilometres(entry.metres)} km</span>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .training {
    display: grid;
    gap: 14px;
  }

  .summary {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    border: 1px solid var(--border);
  }

  .summary > div {
    padding: 10px 12px;
    border-right: 1px solid var(--border);
  }

  .summary > div:last-child {
    border-right: 0;
  }

  .matrix {
    display: grid;
    grid-template-columns: repeat(52, minmax(2px, 1fr));
    align-items: end;
    gap: 2px;
    height: 118px;
    padding: 8px 0 0;
    border-bottom: 1px solid var(--border);
  }

  .week {
    position: relative;
    height: 100%;
    display: flex;
    align-items: flex-end;
    background: var(--surface);
    border-top: 1px solid transparent;
  }

  .week:hover {
    border-top-color: var(--accent);
    background: var(--accent-soft);
  }

  .bar {
    width: 100%;
    background: color-mix(in srgb, var(--accent) calc(var(--intensity) * 100%), var(--border));
    min-height: 2px;
  }

  .days {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 3px;
    background: var(--ink);
  }

  .sports {
    display: grid;
    gap: 7px;
  }

  .sport-row {
    display: grid;
    grid-template-columns: 74px minmax(0, 1fr) 74px;
    align-items: center;
    gap: 8px;
  }

  .sport-row .tiny {
    text-align: right;
  }

  @media (max-width: 760px) {
    .matrix {
      overflow-x: auto;
      grid-template-columns: repeat(52, 6px);
    }

    .summary {
      grid-template-columns: minmax(0, 1fr);
    }

    .summary > div {
      border-right: 0;
      border-bottom: 1px solid var(--border);
    }

    .summary > div:last-child {
      border-bottom: 0;
    }
  }
</style>
