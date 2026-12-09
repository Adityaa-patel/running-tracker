import { get, writable } from 'svelte/store';
import { api } from './api';
import { session } from './auth';

export const unreadNotifications = writable(0);

export async function refreshUnread() {
  if (!get(session)) {
    unreadNotifications.set(0);
    return;
  }
  try {
    const response = await api.notifications(1);
    unreadNotifications.set(response.unread);
  } catch {
    // Keep the last known count when the API is temporarily unavailable.
  }
}

export async function markAllRead() {
  await api.markNotificationsRead();
  unreadNotifications.set(0);
}
