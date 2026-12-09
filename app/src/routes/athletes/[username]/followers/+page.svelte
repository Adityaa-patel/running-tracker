<script lang="ts">
  import { page } from '$app/stores';
  import FollowList from '$lib/components/FollowList.svelte';
</script>

<FollowList username={$page.params.username ?? ''} mode="followers" />
