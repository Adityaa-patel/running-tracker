<script lang="ts">
  import { page } from '$app/stores';
</script>

<div class="empty error-page">
  <div class="eyebrow">Error {$page.status}</div>
  <h1>Off the map.</h1>
  <p>{$page.error?.message ?? 'That page does not exist.'}</p>
  <a class="btn" href="/">Back to the feed</a>
</div>

<style>
  .error-page {
    display: grid;
    justify-items: start;
    gap: 12px;
    text-align: left;
    padding: 48px 24px;
  }

  .error-page p {
    color: var(--ink-secondary);
  }
</style>
