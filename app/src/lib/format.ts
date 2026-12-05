import type { Sport } from './types';

export function formatDistance(metres: number): string {
  if (metres >= 1000) {
    return (metres / 1000).toFixed(metres >= 10000 ? 1 : 2);
  }
  return Math.round(metres).toString();
}

export function formatKilometres(metres: number): string {
  return (metres / 1000).toFixed(metres >= 10000 ? 1 : 2);
}

export function distanceUnit(metres: number): string {
  return metres >= 1000 ? 'km' : 'm';
}

export function formatDuration(seconds: number): string {
  const total = Math.max(0, Math.round(seconds));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
  return `${m}:${String(s).padStart(2, '0')}`;
}

export function formatPace(mps: number): string {
  if (!mps || mps <= 0.1) return '—';
  const secPerKm = 1000 / mps;
  return `${Math.floor(secPerKm / 60)}:${String(Math.round(secPerKm % 60)).padStart(2, '0')}`;
}

export function formatSpeed(mps: number): string {
  if (!mps || mps <= 0.1) return '—';
  return (mps * 3.6).toFixed(1);
}

export function paceLabel(sport: Sport): string {
  return sport === 'ride' || sport === 'gravel_ride' || sport === 'mtb' ? 'km/h' : '/km';
}

export function paceValue(sport: Sport, mps: number): string {
  return sport === 'ride' || sport === 'gravel_ride' || sport === 'mtb'
    ? formatSpeed(mps)
    : formatPace(mps);
}

export function formatDate(value: string): string {
  return new Date(value).toLocaleDateString(undefined, {
    weekday: 'short',
    day: 'numeric',
    month: 'short'
  });
}

export function formatDateTime(value: string): string {
  return new Date(value).toLocaleString(undefined, {
    day: 'numeric',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit'
  });
}

export function formatElevation(metres: number): string {
  return `${Math.round(metres).toLocaleString()} m`;
}

export function sportLabel(sport: Sport): string {
  const labels: Record<Sport, string> = {
    run: 'Run',
    trail_run: 'Trail',
    ride: 'Ride',
    gravel_ride: 'Gravel',
    mtb: 'MTB',
    hike: 'Hike',
    walk: 'Walk',
    swim: 'Swim'
  };
  return labels[sport] ?? sport;
}

export function decodePolyline(encoded: string | null, precision = 5): [number, number][] {
  if (!encoded) return [];
  const factor = Math.pow(10, precision);
  const coordinates: [number, number][] = [];
  let index = 0;
  let lat = 0;
  let lng = 0;

  while (index < encoded.length) {
    let result = 0;
    let shift = 0;
    let byte: number;
    do {
      byte = encoded.charCodeAt(index++) - 63;
      result |= (byte & 0x1f) << shift;
      shift += 5;
    } while (byte >= 0x20);
    lat += result & 1 ? ~(result >> 1) : result >> 1;

    result = 0;
    shift = 0;
    do {
      byte = encoded.charCodeAt(index++) - 63;
      result |= (byte & 0x1f) << shift;
      shift += 5;
    } while (byte >= 0x20);
    lng += result & 1 ? ~(result >> 1) : result >> 1;

    coordinates.push([lng / factor, lat / factor]);
  }

  return coordinates;
}

export function gradientColor(ratio: number, dark = false): string {
  const t = Math.max(0, Math.min(1, ratio));
  const low = dark ? [224, 90, 43] : [217, 56, 30];
  const high = dark ? [236, 235, 230] : [22, 22, 20];
  const rgb = low.map((value, index) => Math.round(value + (high[index] - value) * t));
  return `rgb(${rgb.join(',')})`;
}

export function splitPace(seconds: number, metres: number): string {
  if (!metres) return '—';
  const secPerKm = seconds / (metres / 1000);
  return `${Math.floor(secPerKm / 60)}:${String(Math.round(secPerKm % 60)).padStart(2, '0')}`;
}

export function initials(name: string): string {
  return name
    .split(/\s+/)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase() ?? '')
    .join('');
}

export function metricValue(challenge: { metric: string; target_value: number; current_value: number | null }): {
  current: number;
  target: number;
  unit: string;
} {
  const current = challenge.current_value ?? 0;
  if (challenge.metric === 'moving_seconds') {
    return { current: current / 3600, target: challenge.target_value / 3600, unit: 'h' };
  }
  if (challenge.metric === 'elevation_gain_meters') {
    return { current, target: challenge.target_value, unit: 'm' };
  }
  return { current: current / 1000, target: challenge.target_value / 1000, unit: 'km' };
}
