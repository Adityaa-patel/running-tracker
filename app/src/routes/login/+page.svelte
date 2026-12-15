<script lang="ts">
  import { goto } from '$app/navigation';
  import { session, login, register } from '$lib/auth';

  let mode: 'login' | 'register' = 'login';
  let identifier = '';
  let email = '';
  let username = '';
  let displayName = '';
  let password = '';
  let busy = false;
  let error = '';

  async function submit() {
    if (busy) return;
    busy = true;
    error = '';
    try {
      if (mode === 'login') {
        await login(identifier, password);
      } else {
        await register({
          username,
          email,
          password,
          display_name: displayName || undefined
        });
      }
      await goto('/');
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  $: if ($session) goto('/');
</script>

<svelte:head>
  <title>Veloce / Sign in</title>
</svelte:head>

<div class="auth">
  <section class="auth-intro">
    <div class="eyebrow eyebrow-accent">Veloce telemetry</div>
    <h1>Every metre, accounted for.</h1>
    <p>
      Import a Garmin or Wahoo file, record from the phone, or run the live beacon. The
      processing pipeline runs on the server, so the numbers survive the device.
    </p>
    <div class="auth-rules">
      <div><span class="mono">01</span> Raw .gpx / .fit kept in object storage</div>
      <div><span class="mono">02</span> Kalman-smoothed trace, deadband elevation</div>
      <div><span class="mono">03</span> Privacy circle clipped before anything public</div>
    </div>
  </section>

  <section class="panel auth-form">
    <div class="panel-head">
      <span class="eyebrow">{mode === 'login' ? 'Sign in' : 'Create athlete'}</span>
      <button class="btn btn-ghost" on:click={() => (mode = mode === 'login' ? 'register' : 'login')}>
        {mode === 'login' ? 'Register' : 'Have an account'}
      </button>
    </div>

    <form class="panel-body form-grid" on:submit|preventDefault={submit}>
      {#if mode === 'login'}
        <label class="field">
          <span>Username or email</span>
          <input class="input" bind:value={identifier} autocomplete="username" required />
        </label>
      {:else}
        <label class="field">
          <span>Username</span>
          <input
            class="input"
            bind:value={username}
            autocomplete="username"
            pattern={"[a-z0-9_]{3,32}"}
            title="3-32 lowercase letters, numbers, or underscores"
            required
          />
        </label>
        <label class="field">
          <span>Email</span>
          <input class="input" type="email" bind:value={email} autocomplete="email" required />
        </label>
        <label class="field">
          <span>Display name</span>
          <input class="input" bind:value={displayName} autocomplete="name" />
        </label>
      {/if}

      <label class="field">
        <span>Password</span>
        <input
          class="input"
          type="password"
          bind:value={password}
          autocomplete={mode === 'login' ? 'current-password' : 'new-password'}
          minlength="8"
          required
        />
      </label>

      {#if error}
        <p class="error tiny">{error}</p>
      {/if}

      <button class="btn btn-primary" type="submit" disabled={busy}>
        {busy ? 'Working' : mode === 'login' ? 'Sign in' : 'Create account'}
      </button>

      {#if mode === 'login'}
        <p class="tiny">
          Seeded demo: <span class="mono">lena</span> / <span class="mono">veloce-demo</span>
        </p>
      {/if}
    </form>
  </section>
</div>

<style>
  .auth {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) minmax(320px, 0.8fr);
    gap: 24px;
    align-items: center;
    min-height: 62vh;
  }

  .auth-intro {
    display: grid;
    gap: 16px;
    max-width: 660px;
  }

  .auth-intro p {
    color: var(--ink-secondary);
    max-width: 54ch;
  }

  .auth-rules {
    display: grid;
    gap: 8px;
    margin-top: 6px;
    border-top: 1px solid var(--border);
    padding-top: 14px;
  }

  .auth-rules div {
    display: flex;
    gap: 10px;
    font-size: 13px;
    color: var(--ink-secondary);
  }

  .auth-rules .mono {
    color: var(--accent);
    font-size: 10px;
    letter-spacing: 0.08em;
  }

  .auth-form {
    width: 100%;
  }

  .error {
    color: var(--accent);
  }

  @media (max-width: 900px) {
    .auth {
      grid-template-columns: minmax(0, 1fr);
      align-items: start;
    }
  }
</style>
