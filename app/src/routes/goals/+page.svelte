<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import { session } from '$lib/auth';
  import { formatDate } from '$lib/format';
  import type { Goal, Sport } from '$lib/types';

  const metrics = [
    { value: 'distance_meters', label: 'Distance', unit: 'km' },
    { value: 'elevation_gain_meters', label: 'Elevation', unit: 'm' },
    { value: 'moving_seconds', label: 'Moving time', unit: 'h' },
    { value: 'activity_count', label: 'Activities', unit: '' }
  ];

  const sports: (Sport | 'all')[] = ['all', 'run', 'trail_run', 'ride', 'gravel_ride', 'mtb', 'hike', 'walk', 'swim'];

  let goals: Goal[] = [];
  let loading = true;
  let saving = false;
  let error = '';
  let notice = '';

  let form = {
    title: '',
    metric: 'distance_meters',
    period: 'week',
    sport: 'all',
    target: 30
  };

  onMount(load);

  async function load() {
    if (!$session) {
      loading = false;
      return;
    }
    loading = true;
    error = '';
    try {
      goals = await api.goals();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  function baseTarget(): number {
    if (form.metric === 'distance_meters') return form.target * 1000;
    if (form.metric === 'moving_seconds') return form.target * 3600;
    return form.target;
  }

  async function addGoal() {
    if (saving || !form.title.trim()) return;
    saving = true;
    error = '';
    notice = '';
    try {
      const goal = await api.createGoal({
        title: form.title.trim(),
        metric: form.metric,
        period: form.period,
        sport_type: form.sport === 'all' ? null : form.sport,
        target_value: baseTarget()
      });
      goals = [goal, ...goals];
      form = { ...form, title: '' };
      notice = 'Goal added.';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      saving = false;
    }
  }

  async function remove(goal: Goal) {
    if (!confirm(`Delete the goal “${goal.title}”?`)) return;
    try {
      await api.deleteGoal(goal.id);
      goals = goals.filter((item) => item.id !== goal.id);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  function unitFor(goal: Goal): string {
    if (goal.metric === 'distance_meters') return 'km';
    if (goal.metric === 'moving_seconds') return 'h';
    if (goal.metric === 'elevation_gain_meters') return 'm';
    return '';
  }

  function displayValue(goal: Goal, value: number): string {
    if (goal.metric === 'distance_meters') return (value / 1000).toFixed(value >= 10000 ? 0 : 1);
    if (goal.metric === 'moving_seconds') return (value / 3600).toFixed(1);
    if (goal.metric === 'elevation_gain_meters') return Math.round(value).toLocaleString();
    return String(Math.round(value));
  }

  function percent(goal: Goal): number {
    if (!goal.target_value) return 0;
    return Math.min(100, (goal.current_value / goal.target_value) * 100);
  }

  function daysLeft(goal: Goal): number {
    const end = new Date(`${goal.ends_on}T23:59:59`);
    return Math.max(0, Math.ceil((end.getTime() - Date.now()) / 86_400_000));
  }
</script>

<svelte:head>
  <title>Veloce / Goals</title>
</svelte:head>

<div class="page-head">
  <div>
    <div class="eyebrow eyebrow-accent">Goals</div>
    <h1>Something to aim at.</h1>
    <p>
      Weekly, monthly, or yearly targets. Progress is calculated from the activities already
      in Postgres, so it updates as soon as a run is imported or finished live.
    </p>
  </div>
</div>

{#if !$session}
  <div class="empty"><p>Sign in to set goals.</p><a class="btn" href="/login">Sign in</a></div>
{:else}
  <div class="goal-layout">
    <section class="grid">
      {#if loading}
        <div class="empty"><span class="spinner"></span> Loading goals…</div>
      {:else if goals.length === 0}
        <div class="empty">
          <p>No active goals.</p>
          <p class="tiny">Start with a weekly distance target. It is the one most runners actually keep.</p>
        </div>
      {:else}
        {#each goals as goal (goal.id)}
          {@const unit = unitFor(goal)}
          <article class="panel goal">
            <div class="goal-head">
              <div>
                <div class="eyebrow">
                  {goal.period} · {goal.sport_type ? goal.sport_type.replace('_', ' ') : 'all sports'}
                </div>
                <h2>{goal.title}</h2>
              </div>
              <button class="btn btn-ghost" on:click={() => remove(goal)}>Delete</button>
            </div>
            <div class="goal-progress">
              <div class="metric-value">
                {displayValue(goal, goal.current_value)}<small>{unit}</small>
                <span class="goal-target mono">/ {displayValue(goal, goal.target_value)} {unit}</span>
              </div>
              <div class="progress"><span style={`width:${percent(goal)}%`}></span></div>
            </div>
            <div class="goal-foot mono tiny">
              <span>{percent(goal).toFixed(0)}%</span>
              <span>{formatDate(goal.starts_on)} → {formatDate(goal.ends_on)}</span>
              <span>{daysLeft(goal)}d left</span>
            </div>
          </article>
        {/each}
      {/if}
      {#if error}<div class="empty error-box"><p>{error}</p></div>{/if}
      {#if notice}<div class="empty notice-box"><p>{notice}</p></div>{/if}
    </section>

    <aside class="panel">
      <div class="panel-head"><span class="eyebrow">New goal</span></div>
      <div class="panel-body form-grid">
        <label class="field">
          <span>Title</span>
          <input class="input" bind:value={form.title} maxlength="120" placeholder="Run 30 km this week" />
        </label>
        <label class="field">
          <span>Metric</span>
          <select class="select" bind:value={form.metric}>
            {#each metrics as metric}
              <option value={metric.value}>{metric.label}</option>
            {/each}
          </select>
        </label>
        <div class="grid grid-2">
          <label class="field">
            <span>Period</span>
            <select class="select" bind:value={form.period}>
              <option value="week">Week</option>
              <option value="month">Month</option>
              <option value="year">Year</option>
            </select>
          </label>
          <label class="field">
            <span>Sport</span>
            <select class="select" bind:value={form.sport}>
              {#each sports as sport}
                <option value={sport}>{sport === 'all' ? 'All sports' : sport.replace('_', ' ')}</option>
              {/each}
            </select>
          </label>
        </div>
        <label class="field">
          <span>
            Target
            ({metrics.find((metric) => metric.value === form.metric)?.unit || 'count'})
          </span>
          <input class="input" type="number" min="1" step="1" bind:value={form.target} />
        </label>
        <button class="btn btn-primary" on:click={addGoal} disabled={saving || !form.title.trim()}>
          {saving ? 'Adding' : 'Add goal'}
        </button>
        <p class="tiny">
          Week starts Monday. Month and year use the current calendar period.
        </p>
      </div>
    </aside>
  </div>
{/if}

<style>
  .goal-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 360px;
    gap: 14px;
    align-items: start;
  }

  .goal {
    padding: 16px;
    display: grid;
    gap: 14px;
  }

  .goal-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }

  .goal-head h2 {
    margin-top: 4px;
  }

  .goal-progress {
    display: grid;
    gap: 10px;
  }

  .goal-target {
    font-size: 12px;
    letter-spacing: 0;
    color: var(--ink-secondary);
    margin-left: 6px;
  }

  .goal-foot {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    color: var(--ink-secondary);
    padding-top: 8px;
    border-top: 1px solid var(--border);
  }

  .error-box {
    border-color: var(--accent);
    color: var(--accent);
  }

  .notice-box {
    color: var(--positive);
  }

  @media (max-width: 980px) {
    .goal-layout {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
