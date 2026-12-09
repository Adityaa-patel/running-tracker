import type {
  ActivityDetail,
  ActivitySummary,
  AthleteSummary,
  AuthResponse,
  BeaconView,
  CalendarActivity,
  Challenge,
  Club,
  ClubLeaderboardEntry,
  CommentView,
  FeedResponse,
  Gear,
  Goal,
  LeaderboardEntry,
  LiveStartResponse,
  NotificationResponse,
  Photo,
  ProfileResponse,
  Segment,
  SegmentDetail,
  Sport,
  User,
  Visibility
} from './types';

export const API_BASE = (import.meta.env.PUBLIC_API_URL as string | undefined) ?? 'http://localhost:8080';
export const MARTIN_BASE = (import.meta.env.PUBLIC_MARTIN_URL as string | undefined) ?? 'http://localhost:3000';

let accessToken: string | null = null;

export function setAccessToken(token: string | null) {
  accessToken = token;
}

export function getAccessToken(): string | null {
  return accessToken;
}

async function rawFetch(path: string, init: RequestInit = {}): Promise<Response> {
  const headers = new Headers(init.headers);
  if (accessToken && !headers.has('Authorization')) {
    headers.set('Authorization', `Bearer ${accessToken}`);
  }
  if (init.body && !(init.body instanceof FormData) && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json');
  }

  return fetch(`${API_BASE}${path}`, {
    ...init,
    headers,
    credentials: 'include'
  });
}

let refreshing: Promise<boolean> | null = null;

async function refreshToken(): Promise<boolean> {
  if (!refreshing) {
    refreshing = (async () => {
      const response = await rawFetch('/api/v1/auth/refresh', { method: 'POST' });
      if (!response.ok) {
        accessToken = null;
        return false;
      }
      const session = (await response.json()) as AuthResponse;
      accessToken = session.access_token;
      return true;
    })().finally(() => {
      refreshing = null;
    });
  }
  return refreshing ?? false;
}

async function apiFetch<T>(path: string, init: RequestInit = {}, retry = true): Promise<T> {
  const response = await rawFetch(path, init);
  if (response.status === 401 && retry && !path.startsWith('/api/v1/auth/')) {
    if (await refreshToken()) {
      return apiFetch<T>(path, init, false);
    }
  }

  if (!response.ok) {
    let message = `Request failed (${response.status})`;
    try {
      const payload = await response.json();
      if (payload?.error) message = payload.error;
    } catch {
      // Keep the status message when the body is not JSON.
    }
    throw new Error(message);
  }

  if (response.status === 204) {
    return undefined as T;
  }

  return (await response.json()) as T;
}

export async function restoreAccessToken(): Promise<boolean> {
  return refreshToken();
}

export const api = {
  register(body: {
    username: string;
    email: string;
    password: string;
    display_name?: string;
  }): Promise<AuthResponse> {
    return apiFetch('/api/v1/auth/register', { method: 'POST', body: JSON.stringify(body) }, false);
  },

  login(body: { identifier: string; password: string }): Promise<AuthResponse> {
    return apiFetch('/api/v1/auth/login', { method: 'POST', body: JSON.stringify(body) }, false);
  },

  logout(): Promise<{ ok: boolean }> {
    return apiFetch('/api/v1/auth/logout', { method: 'POST' }, false);
  },

  me(): Promise<User> {
    return apiFetch('/api/v1/auth/me');
  },

  feed(cursor?: string | null): Promise<FeedResponse> {
    const query = new URLSearchParams();
    if (cursor) query.set('cursor', cursor);
    query.set('limit', '20');
    return apiFetch(`/api/v1/feed?${query.toString()}`);
  },

  activity(id: string): Promise<ActivityDetail> {
    return apiFetch(`/api/v1/activities/${id}`);
  },

  uploadActivity(form: FormData): Promise<ActivitySummary> {
    return apiFetch('/api/v1/activities/upload', { method: 'POST', body: form });
  },

  manualActivity(body: Record<string, unknown>): Promise<ActivitySummary> {
    return apiFetch('/api/v1/activities/manual', {
      method: 'POST',
      body: JSON.stringify(body)
    });
  },

  updateActivity(id: string, body: Record<string, unknown>): Promise<ActivitySummary> {
    return apiFetch(`/api/v1/activities/${id}`, {
      method: 'PATCH',
      body: JSON.stringify(body)
    });
  },

  deleteActivity(id: string): Promise<void> {
    return apiFetch(`/api/v1/activities/${id}`, { method: 'DELETE' });
  },

  async downloadGpx(id: string, fallbackName: string) {
    const response = await rawFetch(`/api/v1/activities/${id}/export.gpx`);
    if (!response.ok) throw new Error('Could not export this activity');
    const blob = await response.blob();
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement('a');
    anchor.href = url;
    anchor.download = fallbackName;
    anchor.click();
    URL.revokeObjectURL(url);
  },

  liveStart(body: { sport_type: Sport; title?: string; visibility?: Visibility }): Promise<LiveStartResponse> {
    return apiFetch('/api/v1/activities/live/start', {
      method: 'POST',
      body: JSON.stringify(body)
    });
  },

  liveFinish(id: string): Promise<ActivitySummary> {
    return apiFetch(`/api/v1/activities/live/${id}/finish`, { method: 'POST' });
  },

  addKudos(id: string): Promise<{ kudos_count: number; has_kudos: boolean }> {
    return apiFetch(`/api/v1/activities/${id}/kudos`, { method: 'POST' });
  },

  removeKudos(id: string): Promise<{ kudos_count: number; has_kudos: boolean }> {
    return apiFetch(`/api/v1/activities/${id}/kudos`, { method: 'DELETE' });
  },

  comments(id: string): Promise<CommentView[]> {
    return apiFetch(`/api/v1/activities/${id}/comments`);
  },

  addComment(id: string, body: string, parentId?: string | null): Promise<CommentView> {
    return apiFetch(`/api/v1/activities/${id}/comments`, {
      method: 'POST',
      body: JSON.stringify({ body, parent_id: parentId ?? null })
    });
  },

  profile(username: string): Promise<ProfileResponse> {
    return apiFetch(`/api/v1/athletes/${encodeURIComponent(username)}`);
  },

  searchAthletes(query: string): Promise<AthleteSummary[]> {
    const params = new URLSearchParams({ q: query, limit: '20' });
    return apiFetch(`/api/v1/athletes?${params.toString()}`);
  },

  followers(username: string): Promise<AthleteSummary[]> {
    return apiFetch(`/api/v1/athletes/${encodeURIComponent(username)}/followers`);
  },

  following(username: string): Promise<AthleteSummary[]> {
    return apiFetch(`/api/v1/athletes/${encodeURIComponent(username)}/following`);
  },

  calendar(year: number, month: number): Promise<CalendarActivity[]> {
    return apiFetch(`/api/v1/athletes/me/calendar?year=${year}&month=${month}`);
  },

  updateMe(body: Record<string, unknown>): Promise<User> {
    return apiFetch('/api/v1/athletes/me', {
      method: 'PATCH',
      body: JSON.stringify(body)
    });
  },

  updatePrivacy(body: Record<string, unknown>): Promise<User> {
    return apiFetch('/api/v1/athletes/me/privacy', {
      method: 'PATCH',
      body: JSON.stringify(body)
    });
  },

  follow(id: string): Promise<{ status: string }> {
    return apiFetch(`/api/v1/athletes/${id}/follow`, { method: 'POST' });
  },

  unfollow(id: string): Promise<{ ok: boolean }> {
    return apiFetch(`/api/v1/athletes/${id}/follow`, { method: 'DELETE' });
  },

  acceptFollowRequest(id: string): Promise<{ status: string }> {
    return apiFetch(`/api/v1/athletes/me/follow-requests/${id}/accept`, {
      method: 'POST'
    });
  },

  declineFollowRequest(id: string): Promise<{ status: string }> {
    return apiFetch(`/api/v1/athletes/me/follow-requests/${id}/decline`, {
      method: 'POST'
    });
  },

  gear(): Promise<Gear[]> {
    return apiFetch('/api/v1/gear');
  },

  createGear(body: Record<string, unknown>): Promise<Gear> {
    return apiFetch('/api/v1/gear', { method: 'POST', body: JSON.stringify(body) });
  },

  retireGear(id: string): Promise<Gear> {
    return apiFetch(`/api/v1/gear/${id}/retire`, { method: 'PATCH' });
  },

  exploreSegments(bounds: {
    minLng: number;
    minLat: number;
    maxLng: number;
    maxLat: number;
    sport?: string;
  }): Promise<Segment[]> {
    const params = new URLSearchParams({
      min_lng: String(bounds.minLng),
      min_lat: String(bounds.minLat),
      max_lng: String(bounds.maxLng),
      max_lat: String(bounds.maxLat)
    });
    if (bounds.sport) params.set('sport_type', bounds.sport);
    return apiFetch(`/api/v1/segments/explore?${params.toString()}`);
  },

  createSegment(body: {
    activity_id: string;
    name: string;
    start_index: number;
    end_index: number;
  }): Promise<Segment> {
    return apiFetch('/api/v1/segments', { method: 'POST', body: JSON.stringify(body) });
  },

  segment(id: string): Promise<SegmentDetail> {
    return apiFetch(`/api/v1/segments/${id}`);
  },

  leaderboard(id: string, filter = 'all', clubId?: string): Promise<{ entries: LeaderboardEntry[] }> {
    const params = new URLSearchParams({ filter });
    if (clubId) params.set('club_id', clubId);
    return apiFetch(`/api/v1/segments/${id}/leaderboard?${params.toString()}`);
  },

  clubs(): Promise<Club[]> {
    return apiFetch('/api/v1/clubs');
  },

  createClub(body: Record<string, unknown>): Promise<Club> {
    return apiFetch('/api/v1/clubs', { method: 'POST', body: JSON.stringify(body) });
  },

  joinClub(id: string): Promise<{ ok: boolean }> {
    return apiFetch(`/api/v1/clubs/${id}/join`, { method: 'POST' });
  },

  clubLeaderboard(id: string): Promise<ClubLeaderboardEntry[]> {
    return apiFetch(`/api/v1/clubs/${id}/leaderboard`);
  },

  challenges(): Promise<Challenge[]> {
    return apiFetch('/api/v1/challenges');
  },

  joinChallenge(id: string): Promise<{ ok: boolean }> {
    return apiFetch(`/api/v1/challenges/${id}/join`, { method: 'POST' });
  },

  notifications(limit = 30): Promise<NotificationResponse> {
    return apiFetch(`/api/v1/notifications?limit=${limit}`);
  },

  markNotificationsRead(ids?: string[]): Promise<{ ok: boolean }> {
    return apiFetch('/api/v1/notifications/read', {
      method: 'POST',
      body: JSON.stringify({ ids: ids ?? null })
    });
  },

  goals(): Promise<Goal[]> {
    return apiFetch('/api/v1/goals');
  },

  createGoal(body: Record<string, unknown>): Promise<Goal> {
    return apiFetch('/api/v1/goals', { method: 'POST', body: JSON.stringify(body) });
  },

  setGoalActive(id: string, active: boolean): Promise<{ ok: boolean }> {
    return apiFetch(`/api/v1/goals/${id}`, {
      method: 'PATCH',
      body: JSON.stringify({ active })
    });
  },

  deleteGoal(id: string): Promise<void> {
    return apiFetch(`/api/v1/goals/${id}`, { method: 'DELETE' });
  },

  uploadPhoto(activityId: string, form: FormData): Promise<Photo> {
    return apiFetch(`/api/v1/activities/${activityId}/photos`, {
      method: 'POST',
      body: form
    });
  },

  deletePhoto(id: string): Promise<void> {
    return apiFetch(`/api/v1/photos/${id}`, { method: 'DELETE' });
  },

  beacon(token: string): Promise<BeaconView> {
    return apiFetch(`/api/v1/beacon/${encodeURIComponent(token)}`, {}, false);
  }
};

export function websocketUrl(path: string): string {
  const base = API_BASE.replace(/^http/, 'ws');
  const token = getAccessToken();
  if (!token) return `${base}${path}`;
  return `${base}${path}?token=${encodeURIComponent(token)}`;
}
