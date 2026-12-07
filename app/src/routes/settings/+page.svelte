<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '$lib/api';
  import { session } from '$lib/auth';
  import { formatKilometres } from '$lib/format';
  import type { Gear } from '$lib/types';

  let form: {
    display_name: string;
    bio: string;
    city: string;
    country: string;
    weight_kg: string | number;
    ftp_watts: string | number;
    max_hr: string | number;
    resting_hr: string | number;
    avatar_url: string;
    privacy_default: string;
  } = {
    display_name: '',
    bio: '',
    city: '',
    country: '',
    weight_kg: '',
    ftp_watts: '',
    max_hr: '',
    resting_hr: '',
    avatar_url: '',
    privacy_default: 'public'
  };

  let privacy = {
    lat: '',
    lng: '',
    radius_m: 250,
    clear: false
  };

  let gear: Gear[] = [];
  let newGear: {
    name: string;
    brand: string;
    model: string;
    gear_type: string;
    max_km: string | number;
    is_default: boolean;
  } = {
    name: '',
    brand: '',
    model: '',
    gear_type: 'shoes',
    max_km: '',
    is_default: false
  };

  let savingProfile = false;
  let savingPrivacy = false;
  let savingGear = false;
  let error = '';
  let notice = '';

  onMount(async () => {
    if (!$session) return;
    const user = $session.user;
    form = {
      display_name: user.display_name,
      bio: user.bio ?? '',
      city: user.city ?? '',
      country: user.country ?? '',
      weight_kg: user.weight_kg?.toString() ?? '',
      ftp_watts: user.ftp_watts?.toString() ?? '',
      max_hr: user.max_hr?.toString() ?? '',
      resting_hr: user.resting_hr?.toString() ?? '',
      avatar_url: user.avatar_url ?? '',
      privacy_default: user.privacy_default
    };
    if (user.privacy_zone_lat != null && user.privacy_zone_lng != null) {
      privacy.lat = String(user.privacy_zone_lat);
      privacy.lng = String(user.privacy_zone_lng);
      privacy.radius_m = user.privacy_zone_radius_m;
    }
    try {
      gear = await api.gear();
    } catch {
      gear = [];
    }
  });

  async function saveProfile() {
    if (!$session || savingProfile) return;
    savingProfile = true;
    error = '';
    notice = '';
    try {
      const user = await api.updateMe({
        display_name: form.display_name,
        bio: form.bio || null,
        city: form.city || null,
        country: form.country || null,
        weight_kg: form.weight_kg ? Number(form.weight_kg) : null,
        ftp_watts: form.ftp_watts ? Number(form.ftp_watts) : null,
        max_hr: form.max_hr ? Number(form.max_hr) : null,
        resting_hr: form.resting_hr ? Number(form.resting_hr) : null,
        avatar_url: form.avatar_url || null,
        privacy_default: form.privacy_default
      });
      session.update((current) => (current ? { ...current, user } : current));
      notice = 'Athlete updated.';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      savingProfile = false;
    }
  }

  function locate() {
    if (!navigator.geolocation) {
      error = 'This device has no geolocation.';
      return;
    }
    navigator.geolocation.getCurrentPosition(
      (position) => {
        privacy.lat = position.coords.latitude.toFixed(6);
        privacy.lng = position.coords.longitude.toFixed(6);
        privacy.clear = false;
      },
      (err) => (error = err.message),
      { enableHighAccuracy: true, timeout: 12000 }
    );
  }

  async function savePrivacy() {
    if (!$session || savingPrivacy) return;
    savingPrivacy = true;
    error = '';
    notice = '';
    try {
      const user = await api.updatePrivacy({
        lat: privacy.lat ? Number(privacy.lat) : null,
        lng: privacy.lng ? Number(privacy.lng) : null,
        radius_m: Number(privacy.radius_m),
        clear: privacy.clear
      });
      session.update((current) => (current ? { ...current, user } : current));
      notice = privacy.clear ? 'Privacy zone cleared.' : 'Privacy zone saved.';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      savingPrivacy = false;
    }
  }

  async function addGear() {
    if (savingGear) return;
    if (!newGear.name.trim()) {
      error = 'Give the gear a name.';
      return;
    }
    savingGear = true;
    error = '';
    try {
      const created = await api.createGear({
        name: newGear.name,
        brand: newGear.brand || null,
        model: newGear.model || null,
        gear_type: newGear.gear_type,
        max_distance_m: newGear.max_km ? Number(newGear.max_km) * 1000 : null,
        is_default: newGear.is_default
      });
      gear = [created, ...gear];
      newGear = { name: '', brand: '', model: '', gear_type: 'shoes', max_km: '', is_default: false };
      notice = 'Gear added.';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      savingGear = false;
    }
  }

  async function retire(item: Gear) {
    const updated = await api.retireGear(item.id);
    gear = gear.map((entry) => (entry.id === item.id ? updated : entry));
  }
</script>

<svelte:head>
  <title>Veloce / Settings</title>
</svelte:head>

{#if !$session}
  <div class="empty"><p>Sign in to edit your athlete settings.</p><a class="btn" href="/login">Sign in</a></div>
{:else}
  <div class="page-head">
    <div>
      <div class="eyebrow eyebrow-accent">Athlete settings</div>
      <h1>Calibrate the instrument.</h1>
      <p>
        Weight and heart-rate values drive calorie and relative-effort estimates. The privacy
        centre is applied before a route becomes public.
      </p>
    </div>
    <a class="btn" href={`/athletes/${$session.user.username}`}>View profile</a>
  </div>

  {#if error}<div class="empty error-box"><p>{error}</p></div>{/if}
  {#if notice}<div class="empty notice-box"><p>{notice}</p></div>{/if}

  <div class="settings-grid">
    <section class="panel">
      <div class="panel-head"><span class="eyebrow">Athlete</span></div>
      <div class="panel-body form-grid">
        <label class="field">
          <span>Display name</span>
          <input class="input" bind:value={form.display_name} maxlength="80" />
        </label>
        <label class="field">
          <span>Bio</span>
          <textarea class="textarea" bind:value={form.bio} maxlength="800"></textarea>
        </label>
        <div class="grid grid-2">
          <label class="field"><span>City</span><input class="input" bind:value={form.city} /></label>
          <label class="field"><span>Country</span><input class="input" bind:value={form.country} /></label>
        </div>
        <div class="grid grid-2">
          <label class="field"><span>Weight (kg)</span><input class="input" type="number" step="0.1" bind:value={form.weight_kg} /></label>
          <label class="field"><span>FTP (W)</span><input class="input" type="number" bind:value={form.ftp_watts} /></label>
        </div>
        <div class="grid grid-2">
          <label class="field"><span>Max HR</span><input class="input" type="number" bind:value={form.max_hr} /></label>
          <label class="field"><span>Resting HR</span><input class="input" type="number" bind:value={form.resting_hr} /></label>
        </div>
        <label class="field">
          <span>Avatar URL</span>
          <input class="input" bind:value={form.avatar_url} placeholder="https://…" />
        </label>
        <label class="field">
          <span>Default activity visibility</span>
          <select class="select" bind:value={form.privacy_default}>
            <option value="public">Public</option>
            <option value="followers">Followers</option>
            <option value="private">Private</option>
          </select>
        </label>
        <button class="btn btn-primary" on:click={saveProfile} disabled={savingProfile}>
          {savingProfile ? 'Saving' : 'Save athlete'}
        </button>
      </div>
    </section>

    <section class="panel">
      <div class="panel-head"><span class="eyebrow">Privacy zone</span></div>
      <div class="panel-body form-grid">
        <p class="tiny">
          Points inside this circle are removed from the start and end of every published
          route. The full trace stays private to you.
        </p>
        <div class="grid grid-2">
          <label class="field">
            <span>Latitude</span>
            <input class="input" bind:value={privacy.lat} placeholder="45.9237" />
          </label>
          <label class="field">
            <span>Longitude</span>
            <input class="input" bind:value={privacy.lng} placeholder="6.8694" />
          </label>
        </div>
        <label class="field">
          <span>Radius · {privacy.radius_m} m</span>
          <input class="range" type="range" min="100" max="1000" step="50" bind:value={privacy.radius_m} />
        </label>
        <label class="switch">
          <input type="checkbox" bind:checked={privacy.clear} />
          <span class="mono">Clear zone</span>
        </label>
        <div class="toolbar">
          <button class="btn" on:click={locate}>Use current location</button>
          <button class="btn btn-primary" on:click={savePrivacy} disabled={savingPrivacy}>
            {savingPrivacy ? 'Saving' : 'Save privacy'}
          </button>
        </div>
      </div>
    </section>

    <section class="panel">
      <div class="panel-head">
        <span class="eyebrow">Gear</span>
        <span class="mono tiny">{gear.length}</span>
      </div>
      <div class="gear-list">
        {#each gear as item}
          <div class="gear">
            <div class="gear-head">
              <strong>{item.name}</strong>
              <span class="tag">{item.gear_type}</span>
            </div>
            <div class="tiny mono">
              {formatKilometres(item.total_distance_m)} km
              {#if item.max_distance_m} / {formatKilometres(item.max_distance_m)} km{/if}
              {#if item.is_default} · default{/if}
              {#if item.retired} · retired{/if}
            </div>
            {#if item.max_distance_m}
              <div class="progress">
                <span style={`width:${Math.min(100, (item.total_distance_m / item.max_distance_m) * 100)}%`}></span>
              </div>
            {/if}
            {#if !item.retired}
              <button class="btn btn-ghost" on:click={() => retire(item)}>Retire</button>
            {/if}
          </div>
        {/each}
      </div>
    </section>

    <section class="panel">
      <div class="panel-head"><span class="eyebrow">Add gear</span></div>
      <div class="panel-body form-grid">
        <label class="field"><span>Name</span><input class="input" bind:value={newGear.name} /></label>
        <div class="grid grid-2">
          <label class="field"><span>Brand</span><input class="input" bind:value={newGear.brand} /></label>
          <label class="field"><span>Model</span><input class="input" bind:value={newGear.model} /></label>
        </div>
        <div class="grid grid-2">
          <label class="field">
            <span>Type</span>
            <select class="select" bind:value={newGear.gear_type}>
              <option value="shoes">Shoes</option>
              <option value="bike">Bike</option>
            </select>
          </label>
          <label class="field"><span>Replacement (km)</span><input class="input" type="number" bind:value={newGear.max_km} /></label>
        </div>
        <label class="switch">
          <input type="checkbox" bind:checked={newGear.is_default} />
          <span class="mono">Default for this type</span>
        </label>
        <button class="btn btn-primary" on:click={addGear} disabled={savingGear}>
          {savingGear ? 'Adding' : 'Add gear'}
        </button>
      </div>
    </section>
  </div>
{/if}

<style>
  .settings-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
    align-items: start;
  }

  .gear-list {
    display: grid;
  }

  .gear {
    display: grid;
    gap: 6px;
    padding: 11px 14px;
    border-bottom: 1px solid var(--border);
  }

  .gear:last-child {
    border-bottom: 0;
  }

  .gear-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .switch {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .switch input {
    accent-color: var(--accent);
  }

  .switch span {
    font-size: 10px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--ink-secondary);
  }

  .range {
    width: 100%;
    accent-color: var(--accent);
  }

  .error-box {
    margin-bottom: 12px;
    border-color: var(--accent);
    color: var(--accent);
  }

  .notice-box {
    margin-bottom: 12px;
    color: var(--positive);
  }

  @media (max-width: 980px) {
    .settings-grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
