<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import { session } from '$lib/auth';
  import { formatDateTime } from '$lib/format';
  import type { CommentView } from '$lib/types';

  export let activityId: string;
  export let oncount: ((count: number) => void) | null = null;

  let comments: CommentView[] = [];
  let body = '';
  let loading = true;
  let posting = false;
  let error = '';

  onMount(async () => {
    try {
      comments = await api.comments(activityId);
    } catch (err) {
      error = String(err);
    } finally {
      loading = false;
    }
  });

  async function submit() {
    if (!$session || !body.trim() || posting) return;
    posting = true;
    error = '';
    try {
      const comment = await api.addComment(activityId, body.trim());
      comments = [...comments, comment];
      oncount?.(comments.length);
      body = '';
    } catch (err) {
      error = String(err);
    } finally {
      posting = false;
    }
  }

  $: roots = comments.filter((comment) => !comment.parent_id);
  $: children = (parentId: string) => comments.filter((comment) => comment.parent_id === parentId);
</script>

<div class="comments">
  {#if loading}
    <div class="tiny mono">LOADING COMMENTS…</div>
  {:else}
    {#each roots as comment (comment.id)}
      <div class="comment">
        <div class="comment-head">
          <strong>{comment.display_name}</strong>
          <span class="tiny mono">{formatDateTime(comment.created_at)}</span>
        </div>
        <p>{comment.body}</p>
        {#each children(comment.id) as reply (reply.id)}
          <div class="reply">
            <div class="comment-head">
              <strong>{reply.display_name}</strong>
              <span class="tiny mono">{formatDateTime(reply.created_at)}</span>
            </div>
            <p>{reply.body}</p>
          </div>
        {/each}
      </div>
    {/each}
    {#if comments.length === 0}
      <div class="tiny">No comments yet.</div>
    {/if}
  {/if}

  {#if $session}
    <form class="comment-form" on:submit|preventDefault={submit}>
      <input
        class="input"
        bind:value={body}
        maxlength="2000"
        placeholder="Add a comment"
        aria-label="Add a comment"
      />
      <button class="btn" type="submit" disabled={posting || !body.trim()}>
        {posting ? 'Sending' : 'Post'}
      </button>
    </form>
  {:else}
    <div class="tiny"><a href="/login">Sign in</a> to comment.</div>
  {/if}

  {#if error}
    <div class="tiny error">{error}</div>
  {/if}
</div>

<style>
  .comments {
    padding: 12px 14px;
    border-top: 1px solid var(--border);
    background: var(--surface);
    display: grid;
    gap: 12px;
  }

  .comment + .comment {
    border-top: 1px solid var(--border);
    padding-top: 10px;
  }

  .comment-head {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    align-items: baseline;
  }

  .comment p {
    margin-top: 4px;
    font-size: 13px;
    color: var(--ink);
  }

  .reply {
    margin: 10px 0 0 18px;
    padding-left: 10px;
    border-left: 1px solid var(--border-strong);
  }

  .comment-form {
    display: flex;
    gap: 8px;
  }

  .comment-form .input {
    flex: 1;
  }

  .error {
    color: var(--accent);
  }
</style>
