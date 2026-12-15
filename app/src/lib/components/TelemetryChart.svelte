<script lang="ts">
  import type { Sport, StreamPoint } from '$lib/types';
  import { formatDuration, formatPace, formatSpeed } from '$lib/format';

  export let streams: StreamPoint[] = [];
  export let sport: Sport = 'run';
  export let onscrub: (index: number | null) => void = () => {};
  export let externalIndex: number | null = null;
  export let height = 300;

  const width = 1000;
  const pad = { left: 54, right: 18, top: 16, bottom: 28 };

  let hover: number | null = null;

  $: data = downsample(streams, 720);
  $: last = Math.max(data.length - 1, 1);
  $: elapsed = data.length ? data[data.length - 1].elapsed_sec : 1;
  $: elevations = data.map((point) => point.elevation_m ?? 0);
  $: speeds = data.map((point) => point.speed_mps ?? 0);
  $: hearts = data.map((point) => point.heart_rate ?? 0);
  $: powers = data.map((point) => point.watts ?? 0);
  $: minEle = Math.min(...elevations, 0);
  $: maxEle = Math.max(...elevations, 1);
  $: maxSpeed = Math.max(...speeds, 0.5);
  $: maxHeart = Math.max(...hearts, 120);
  $: maxPower = Math.max(...powers, 100);
  $: activeIndex = hover ?? externalIndex;
  $: activePoint = activeIndex != null ? data[activeIndex] : null;
  $: activeFrame =
    activeIndex != null
      ? {
          x: xAt(activeIndex),
          elevation: yElevation(elevations[activeIndex] ?? 0),
          speed: ySpeed(speeds[activeIndex] ?? 0),
          heart: yHeart(hearts[activeIndex] ?? 0),
          power: yPower(powers[activeIndex] ?? 0)
        }
      : null;
  $: elevationArea = areaPath(elevations, yElevation);
  $: speedPath = linePath(speeds, ySpeed);
  $: heartPath = linePath(hearts, yHeart);
  $: powerPath = linePath(powers, yPower);

  function downsample(points: StreamPoint[], limit: number): StreamPoint[] {
    if (points.length <= limit) return points;
    const step = Math.ceil(points.length / limit);
    return points.filter((_, index) => index % step === 0 || index === points.length - 1);
  }

  function xAt(index: number): number {
    return pad.left + (index / last) * (width - pad.left - pad.right);
  }

  function yElevation(value: number): number {
    const top = pad.top + 16;
    const bottom = height * 0.52;
    return bottom - ((value - minEle) / Math.max(maxEle - minEle, 1)) * (bottom - top);
  }

  function ySpeed(value: number): number {
    const top = height * 0.56;
    const bottom = height * 0.72;
    return bottom - (value / maxSpeed) * (bottom - top);
  }

  function yHeart(value: number): number {
    const top = height * 0.58;
    const bottom = height * 0.86;
    return bottom - (value / maxHeart) * (bottom - top);
  }

  function yPower(value: number): number {
    const top = height * 0.62;
    const bottom = height * 0.9;
    return bottom - (value / maxPower) * (bottom - top);
  }

  function linePath(values: number[], projector: (value: number) => number): string {
    if (values.length < 2) return '';
    return values
      .map((value, index) => `${index === 0 ? 'M' : 'L'}${xAt(index).toFixed(2)},${projector(value).toFixed(2)}`)
      .join(' ');
  }

  function areaPath(values: number[], projector: (value: number) => number): string {
    if (values.length < 2) return '';
    const top = values
      .map((value, index) => `${index === 0 ? 'M' : 'L'}${xAt(index).toFixed(2)},${projector(value).toFixed(2)}`)
      .join(' ');
    return `${top} L${xAt(values.length - 1).toFixed(2)},${(height * 0.52).toFixed(2)} L${pad.left},${(height * 0.52).toFixed(2)} Z`;
  }

  function locate(event: PointerEvent): number | null {
    const target = event.currentTarget as SVGSVGElement;
    const rect = target.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width));
    if (!data.length) return null;
    return Math.round(ratio * last);
  }

  function handleMove(event: PointerEvent) {
    const index = locate(event);
    if (index === null) return;
    hover = index;
    onscrub(index);
  }

  function handleLeave() {
    hover = null;
    onscrub(null);
  }

  function handleKey(event: KeyboardEvent) {
    if (!data.length) return;
    const current = activeIndex ?? 0;
    let next = current;
    if (event.key === 'ArrowRight') next = Math.min(last, current + 1);
    else if (event.key === 'ArrowLeft') next = Math.max(0, current - 1);
    else if (event.key === 'Home') next = 0;
    else if (event.key === 'End') next = last;
    else return;
    event.preventDefault();
    hover = next;
    onscrub(next);
  }

  function speedText(value: number): string {
    return sport === 'ride' || sport === 'gravel_ride' || sport === 'mtb'
      ? `${formatSpeed(value)} km/h`
      : `${formatPace(value)} /km`;
  }
</script>

<div class="telemetry">
  <div class="readout">
    <div>
      <div class="eyebrow">Scrub</div>
      <div class="mono big">
        {activePoint ? formatDuration(activePoint.elapsed_sec) : formatDuration(elapsed)}
      </div>
    </div>
    <div>
      <div class="eyebrow">Elevation</div>
      <div class="mono big">
        {activePoint?.elevation_m != null ? Math.round(activePoint.elevation_m) : '—'}<small>m</small>
      </div>
    </div>
    <div>
      <div class="eyebrow">{sport === 'ride' ? 'Speed' : 'Pace'}</div>
      <div class="mono big">{activePoint ? speedText(activePoint.speed_mps ?? 0) : '—'}</div>
    </div>
    <div>
      <div class="eyebrow">Heart</div>
      <div class="mono big">{activePoint?.heart_rate ?? '—'}<small>bpm</small></div>
    </div>
    <div>
      <div class="eyebrow">Power</div>
      <div class="mono big">{activePoint?.watts ?? '—'}<small>W</small></div>
    </div>
    <div>
      <div class="eyebrow">Grade</div>
      <div class="mono big">
        {activePoint?.grade_percent != null ? activePoint.grade_percent.toFixed(1) : '—'}<small>%</small>
      </div>
    </div>
  </div>

  <div class="chart-wrap" style={`--chart-height:${height}px`}>
    <svg
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="none"
      role="slider"
      tabindex="0"
      aria-label="Elevation, pace, heart rate and power chart. Use left and right arrows to scrub."
      aria-orientation="horizontal"
      aria-valuemin="0"
      aria-valuemax={last}
      aria-valuenow={activeIndex ?? 0}
      aria-valuetext={activePoint ? `${formatDuration(activePoint.elapsed_sec)}, ${Math.round(activePoint.elevation_m ?? 0)} metres` : 'Start of activity'}
      on:pointermove={handleMove}
      on:pointerleave={handleLeave}
      on:pointerdown={handleMove}
      on:keydown={handleKey}
    >
      <defs>
        <linearGradient id="elevationFill" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stop-color="var(--accent)" stop-opacity="0.24" />
          <stop offset="100%" stop-color="var(--accent)" stop-opacity="0.02" />
        </linearGradient>
      </defs>

      {#each [0, 1, 2, 3] as line}
        <line
          x1={pad.left}
          x2={width - pad.right}
          y1={pad.top + line * ((height - pad.top - pad.bottom) / 3)}
          y2={pad.top + line * ((height - pad.top - pad.bottom) / 3)}
          stroke="var(--border)"
          stroke-width="0.5"
        />
      {/each}

      <path d={elevationArea} fill="url(#elevationFill)" stroke="none" />
      <path d={elevationArea} fill="none" stroke="var(--contour)" stroke-width="1" opacity="0.8" />
      <path d={speedPath} fill="none" stroke="var(--accent)" stroke-width="1.6" vector-effect="non-scaling-stroke" />
      <path d={heartPath} fill="none" stroke="var(--warning)" stroke-width="1.2" stroke-dasharray="3 3" vector-effect="non-scaling-stroke" />
      <path d={powerPath} fill="none" stroke="var(--positive)" stroke-width="1.2" opacity="0.85" vector-effect="non-scaling-stroke" />

      {#if activeFrame}
        <line
          x1={activeFrame.x}
          x2={activeFrame.x}
          y1={pad.top}
          y2={height - pad.bottom}
          stroke="var(--ink)"
          stroke-width="0.8"
        />
        <circle cx={activeFrame.x} cy={activeFrame.elevation} r="3" fill="var(--accent)" />
        <circle cx={activeFrame.x} cy={activeFrame.speed} r="2.4" fill="var(--accent)" />
        <circle cx={activeFrame.x} cy={activeFrame.heart} r="2.4" fill="var(--warning)" />
        <circle cx={activeFrame.x} cy={activeFrame.power} r="2.4" fill="var(--positive)" />
      {/if}

      <text x={pad.left} y={height - 8} class="axis-label">0:00</text>
      <text x={width / 2} y={height - 8} text-anchor="middle" class="axis-label">
        {formatDuration(elapsed / 2)}
      </text>
      <text x={width - pad.right} y={height - 8} text-anchor="end" class="axis-label">
        {formatDuration(elapsed)}
      </text>
      <text x={pad.left - 6} y={pad.top + 8} text-anchor="end" class="axis-label">
        {Math.round(maxEle)}m
      </text>
      <text x={pad.left - 6} y={height * 0.86} text-anchor="end" class="axis-label">
        {Math.round(maxHeart)}bpm
      </text>
    </svg>
  </div>
</div>

<style>
  .telemetry {
    border: 1px solid var(--border);
    background: var(--surface-raised);
  }

  .readout {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    border-bottom: 1px solid var(--border);
  }

  .readout > div {
    padding: 9px 11px;
    border-right: 1px solid var(--border);
  }

  .readout > div:last-child {
    border-right: 0;
  }

  .big {
    font-size: clamp(14px, 1.4vw, 18px);
    font-weight: 500;
    margin-top: 3px;
    white-space: nowrap;
  }

  .big small {
    font-size: 9px;
    color: var(--ink-secondary);
    margin-left: 2px;
  }

  .chart-wrap {
    width: 100%;
    height: var(--chart-height);
  }

  svg {
    width: 100%;
    height: 100%;
    display: block;
    touch-action: none;
    cursor: crosshair;
  }

  svg:focus-visible {
    outline-offset: -2px;
  }

  :global(.axis-label) {
    fill: var(--ink-muted);
    font-family: var(--font-mono);
    font-size: 11px;
  }

  @media (max-width: 760px) {
    .readout {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }

    .readout > div:nth-child(3n) {
      border-right: 0;
    }

    .readout > div:nth-child(n + 4) {
      border-top: 1px solid var(--border);
    }
  }
</style>
