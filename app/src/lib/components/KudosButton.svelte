<script lang="ts">
  export let count = 0;
  export let active = false;
  export let disabled = false;
  export let onclick: () => void = () => {};

  let burst = false;

  function handle() {
    if (disabled) return;
    burst = true;
    setTimeout(() => (burst = false), 280);
    onclick();
  }
</script>

<button
  class="kudos"
  class:active
  class:burst
  {disabled}
  on:click={handle}
  aria-pressed={active}
  aria-label={active ? 'Remove kudos' : 'Give kudos'}
>
  <span class="mark" aria-hidden="true">▲</span>
  <span class="mono">{count}</span>
  <span class="label">Kudos</span>
</button>

<style>
  .kudos {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 12px;
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    background: transparent;
    color: var(--ink);
    font-family: var(--font-mono);
    font-size: 11px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .kudos:hover:not(:disabled) {
    border-color: var(--accent);
    color: var(--accent);
  }

  .kudos.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent);
  }

  .kudos:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .mark {
    font-size: 9px;
    transform: translateY(-1px);
  }

  .label {
    color: var(--ink-secondary);
  }

  .active .label {
    color: var(--accent);
  }

  .burst .mark {
    animation: pop 260ms cubic-bezier(0.2, 0.9, 0.3, 1.3);
  }

  @keyframes pop {
    0% {
      transform: scale(0.6) translateY(0);
    }
    60% {
      transform: scale(1.5) translateY(-4px);
    }
    100% {
      transform: scale(1) translateY(-1px);
    }
  }
</style>
