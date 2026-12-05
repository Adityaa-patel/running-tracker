import { writable } from 'svelte/store';
import { browser } from '$app/environment';

export type Theme = 'light' | 'dark';

function initialTheme(): Theme {
  if (!browser) return 'light';
  const stored = localStorage.getItem('veloce-theme');
  if (stored === 'dark' || stored === 'light') return stored;
  return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

export const theme = writable<Theme>(browser ? initialTheme() : 'light');

export function startTheme() {
  if (!browser) return;
  const value = initialTheme();
  theme.set(value);
  document.documentElement.dataset.theme = value;
  theme.subscribe((next) => {
    document.documentElement.dataset.theme = next;
    localStorage.setItem('veloce-theme', next);
  });
}

export function toggleTheme() {
  theme.update((value) => (value === 'light' ? 'dark' : 'light'));
}
