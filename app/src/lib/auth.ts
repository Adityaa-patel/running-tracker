import { writable } from 'svelte/store';
import { browser } from '$app/environment';
import { api, restoreAccessToken, setAccessToken } from './api';
import type { User } from './types';

export interface Session {
  user: User;
  token: string;
}

export const session = writable<Session | null>(null);

export function setSession(user: User, token: string) {
  setAccessToken(token);
  session.set({ user, token });
}

export function clearSession() {
  setAccessToken(null);
  session.set(null);
}

export async function initSession() {
  if (!browser) return;
  try {
    await restoreAccessToken();
    const user = await api.me();
    const { getAccessToken } = await import('./api');
    const token = getAccessToken() ?? '';
    setSession(user, token);
  } catch {
    clearSession();
  }
}

export async function login(identifier: string, password: string) {
  const response = await api.login({ identifier, password });
  setSession(response.user, response.access_token);
  return response.user;
}

export async function register(body: {
  username: string;
  email: string;
  password: string;
  display_name?: string;
}) {
  const response = await api.register(body);
  setSession(response.user, response.access_token);
  return response.user;
}

export async function logout() {
  try {
    await api.logout();
  } finally {
    clearSession();
  }
}
