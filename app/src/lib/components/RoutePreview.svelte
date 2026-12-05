<script lang="ts">
  import { decodePolyline } from '$lib/format';

  export let polyline: string | null = null;
  export let color = 'var(--accent)';
  export let height = 96;

  $: points = decodePolyline(polyline);
  $: path = buildPath(points);

  function buildPath(coords: [number, number][]): string {
    if (coords.length < 2) return '';
    let minX = coords[0][0];
    let maxX = coords[0][0];
    let minY = coords[0][1];
    let maxY = coords[0][1];
    for (const [x, y] of coords) {
      minX = Math.min(minX, x);
      maxX = Math.max(maxX, x);
      minY = Math.min(minY, y);
      maxY = Math.max(maxY, y);
    }
    const spanX = maxX - minX || 1;
    const spanY = maxY - minY || 1;
    return coords
      .map(([x, y], index) => {
        const px = ((x - minX) / spanX) * 100;
        const py = 100 - ((y - minY) / spanY) * 100;
        return `${index === 0 ? 'M' : 'L'}${px.toFixed(2)},${py.toFixed(2)}`;
      })
      .join(' ');
  }
</script>

<div class="preview" style={`height:${height}px`}>
  {#if path}
    <svg viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label="Route shape">
      <path d={path} fill="none" stroke={color} stroke-width="2" vector-effect="non-scaling-stroke" />
    </svg>
  {:else}
    <div class="preview-empty mono">NO GPS TRACE</div>
  {/if}
</div>

<style>
  .preview {
    position: relative;
    width: 100%;
    background: var(--surface);
    border: 1px solid var(--border);
    overflow: hidden;
  }

  svg {
    width: 100%;
    height: 100%;
    display: block;
  }

  .preview-empty {
    display: grid;
    place-items: center;
    height: 100%;
    font-size: 10px;
    letter-spacing: 0.12em;
    color: var(--ink-muted);
  }
</style>
