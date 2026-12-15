import { deletePoints, savePoint, type StoredPoint } from './offline';

export type RecorderStatus = 'idle' | 'recording' | 'paused' | 'error';

export interface RecorderUpdate {
  status: RecorderStatus;
  elapsed: number;
  moving: number;
  distance: number;
  elevationGain: number;
  currentSpeed: number;
  rollingPace: number;
  points: number;
  lastPoint: StoredPoint | null;
  accuracy: number | null;
  error: string | null;
}

export interface RecorderOptions {
  sessionId: string;
  simulator: boolean;
}

const EARTH_RADIUS_M = 6_371_008.8;

function distance(lat1: number, lng1: number, lat2: number, lng2: number): number {
  const phi1 = (lat1 * Math.PI) / 180;
  const phi2 = (lat2 * Math.PI) / 180;
  const dPhi = ((lat2 - lat1) * Math.PI) / 180;
  const dLambda = ((lng2 - lng1) * Math.PI) / 180;
  const a =
    Math.sin(dPhi / 2) ** 2 +
    Math.cos(phi1) * Math.cos(phi2) * Math.sin(dLambda / 2) ** 2;
  return 2 * EARTH_RADIUS_M * Math.atan2(Math.sqrt(a), Math.sqrt(1 - a));
}

interface SimulatorPoint {
  lat: number;
  lng: number;
  elevation: number;
  heartRate: number;
  cadence: number;
  watts: number;
}

function simulatorRoute(): SimulatorPoint[] {
  const points: SimulatorPoint[] = [];
  const count = 900;
  for (let index = 0; index < count; index += 1) {
    const angle = (index / count) * Math.PI * 2;
    const radius = 0.0046 + Math.sin(angle * 3) * 0.0007;
    points.push({
      lat: 45.9237 + Math.sin(angle) * radius * 0.62,
      lng: 6.8694 + Math.cos(angle) * radius,
      elevation: 1040 + Math.sin(angle * 2) * 55 + Math.sin(angle * 5) * 9,
      heartRate: Math.round(142 + Math.sin(angle * 3) * 16),
      cadence: Math.round(168 + Math.sin(angle * 4) * 6),
      watts: Math.round(218 + Math.sin(angle * 2) * 45)
    });
  }
  return points;
}

export class Recorder {
  status: RecorderStatus = 'idle';
  elapsed = 0;
  moving = 0;
  distance = 0;
  elevationGain = 0;
  currentSpeed = 0;
  rollingPace = 0;
  points = 0;
  lastPoint: StoredPoint | null = null;
  accuracy: number | null = null;
  error: string | null = null;
  track: [number, number][] = [];

  onUpdate: (update: RecorderUpdate) => void = () => {};
  onBatch: (points: StoredPoint[]) => Promise<boolean> = async () => true;

  private sessionId = '';
  private startedAt = 0;
  private pausedAt: number | null = null;
  private pausedTotal = 0;
  private lastAccepted: StoredPoint | null = null;
  private elevationReference: number | null = null;
  private recent: { time: number; distance: number }[] = [];
  private pending: StoredPoint[] = [];
  private clockTimer: ReturnType<typeof setInterval> | null = null;
  private flushTimer: ReturnType<typeof setInterval> | null = null;
  private simulatorTimer: ReturnType<typeof setInterval> | null = null;
  private watchId: number | null = null;
  private tauriWatchId: number | null = null;
  private simulatorIndex = 0;
  private simulator: SimulatorPoint[] = [];
  private flushing = false;

  async start(options: RecorderOptions, simulator: boolean) {
    this.reset();
    this.sessionId = options.sessionId;
    this.status = 'recording';
    this.startedAt = Date.now();

    this.clockTimer = setInterval(() => this.tickClock(), 500);
    this.flushTimer = setInterval(() => void this.flush(), 3000);

    if (simulator) {
      this.simulator = simulatorRoute();
      this.simulatorTimer = setInterval(() => this.simulatorStep(), 1000);
      this.simulatorStep();
    } else {
      await this.startGps();
    }

    this.emit();
  }

  pause() {
    if (this.status !== 'recording') return;
    this.status = 'paused';
    this.pausedAt = Date.now();
    this.emit();
  }

  resume() {
    if (this.status !== 'paused') return;
    if (this.pausedAt) this.pausedTotal += Date.now() - this.pausedAt;
    this.pausedAt = null;
    this.status = 'recording';
    this.emit();
  }

  async finish(): Promise<RecorderUpdate> {
    this.clearTimers();
    await this.stopGps();
    await this.flush(true);
    this.status = 'idle';
    this.emit();
    return this.snapshot();
  }

  async discard() {
    this.clearTimers();
    await this.stopGps();
    this.pending = [];
    this.status = 'idle';
    this.emit();
  }

  snapshot(): RecorderUpdate {
    return {
      status: this.status,
      elapsed: this.elapsed,
      moving: this.moving,
      distance: this.distance,
      elevationGain: this.elevationGain,
      currentSpeed: this.currentSpeed,
      rollingPace: this.rollingPace,
      points: this.points,
      lastPoint: this.lastPoint,
      accuracy: this.accuracy,
      error: this.error
    };
  }

  private reset() {
    this.clearTimers();
    this.status = 'idle';
    this.elapsed = 0;
    this.moving = 0;
    this.distance = 0;
    this.elevationGain = 0;
    this.currentSpeed = 0;
    this.rollingPace = 0;
    this.points = 0;
    this.lastPoint = null;
    this.lastAccepted = null;
    this.elevationReference = null;
    this.accuracy = null;
    this.error = null;
    this.track = [];
    this.pending = [];
    this.recent = [];
    this.pausedAt = null;
    this.pausedTotal = 0;
    this.simulatorIndex = 0;
  }

  private tickClock() {
    if (this.status === 'idle') return;
    const now = Date.now();
    const paused = this.pausedAt ? now - this.pausedAt : 0;
    this.elapsed = (now - this.startedAt - this.pausedTotal - paused) / 1000;
    this.emit();
  }

  private simulatorStep() {
    if (this.status !== 'recording') return;
    const point = this.simulator[this.simulatorIndex % this.simulator.length];
    this.simulatorIndex += 1;
    void this.ingest({
      lat: point.lat,
      lng: point.lng,
      elevation: point.elevation,
      recorded_at: new Date().toISOString(),
      speed_mps: 3.2,
      accuracy_m: 3,
      heart_rate: point.heartRate,
      cadence: point.cadence,
      watts: point.watts,
      temperature_c: 12,
      battery_level: 0.82
    });
  }

  private async startGps() {
    if (typeof window === 'undefined') return;
    const tauri = '__TAURI_INTERNALS__' in window;

    if (tauri) {
      try {
        const geo: any = await import('@tauri-apps/plugin-geolocation');
        const permission = await geo.checkPermissions();
        if (permission.location !== 'granted') {
          await geo.requestPermissions(['location']);
        }
        const id = await geo.watchPosition(
          { enableHighAccuracy: true, maximumAge: 0, timeout: 15000 },
          (position: any) => this.handleNativePosition(position),
          (err: any) => this.fail(String(err))
        );
        this.tauriWatchId = typeof id === 'number' ? id : null;
        return;
      } catch (err) {
        this.fail(`Native GPS unavailable: ${String(err)}`);
      }
    }

    if (!navigator.geolocation) {
      this.fail('This device does not expose a GPS. Use the simulator.');
      return;
    }

    this.watchId = navigator.geolocation.watchPosition(
      (position) => {
        this.ingest({
          lat: position.coords.latitude,
          lng: position.coords.longitude,
          elevation: position.coords.altitude,
          recorded_at: new Date(position.timestamp).toISOString(),
          speed_mps: position.coords.speed,
          accuracy_m: position.coords.accuracy,
          heart_rate: null,
          cadence: null,
          watts: null,
          temperature_c: null,
          battery_level: null
        });
      },
      (err) => this.fail(err.message),
      { enableHighAccuracy: true, maximumAge: 0, timeout: 15000 }
    );
  }

  private handleNativePosition(position: any) {
    this.accuracy = position.coords.accuracy ?? null;
    void this.ingest({
      lat: position.coords.latitude,
      lng: position.coords.longitude,
      elevation: position.coords.altitude,
      recorded_at: new Date(position.timestamp).toISOString(),
      speed_mps: position.coords.speed,
      accuracy_m: position.coords.accuracy,
      heart_rate: null,
      cadence: null,
      watts: null,
      temperature_c: null,
      battery_level: null
    });
  }

  private async stopGps() {
    if (this.watchId !== null && navigator.geolocation) {
      navigator.geolocation.clearWatch(this.watchId);
      this.watchId = null;
    }
    if (this.tauriWatchId !== null) {
      try {
        const geo: any = await import('@tauri-apps/plugin-geolocation');
        await geo.clearWatch(this.tauriWatchId);
      } catch {
        // Permission may have been revoked. Nothing else to clean up.
      }
      this.tauriWatchId = null;
    }
  }

  private async ingest(point: Omit<StoredPoint, 'sessionId'>) {
    if (this.status !== 'recording') return;
    if (point.accuracy_m !== null && point.accuracy_m > 30) return;
    if (!Number.isFinite(point.lat) || !Number.isFinite(point.lng)) return;

    this.accuracy = point.accuracy_m;

    if (this.lastAccepted) {
      const metres = distance(
        this.lastAccepted.lat,
        this.lastAccepted.lng,
        point.lat,
        point.lng
      );
      const previousTime = new Date(this.lastAccepted.recorded_at).getTime();
      const currentTime = new Date(point.recorded_at).getTime();
      const dt = Math.max((currentTime - previousTime) / 1000, 0.001);
      const speed = metres / dt;

      if (speed > 14) {
        return;
      }

      this.distance += metres;
      this.currentSpeed = speed;
      if (speed >= 0.45) {
        this.moving += dt;
      }

      if (this.elevationReference === null && point.elevation !== null) {
        this.elevationReference = point.elevation;
      } else if (point.elevation !== null && this.elevationReference !== null) {
        const delta = point.elevation - this.elevationReference;
        if (delta >= 1.5) {
          this.elevationGain += delta;
          this.elevationReference = point.elevation;
        } else if (delta <= -1.5) {
          this.elevationReference = point.elevation;
        }
      }

      this.recent.push({ time: currentTime / 1000, distance: this.distance });
      while (this.recent.length > 0 && currentTime / 1000 - this.recent[0].time > 30) {
        this.recent.shift();
      }
      const span = currentTime / 1000 - (this.recent[0]?.time ?? currentTime / 1000);
      const covered = this.distance - (this.recent[0]?.distance ?? this.distance);
      this.rollingPace = span > 4 ? covered / span : this.currentSpeed;
    }

    const stored: StoredPoint = { ...point, sessionId: this.sessionId };
    const dbId = await savePoint(stored);
    const accepted = { ...stored, dbId: dbId ?? undefined };
    this.lastAccepted = accepted;
    this.lastPoint = accepted;
    this.points += 1;
    this.pending.push(accepted);
    this.track.push([point.lng, point.lat]);
    this.emit();
  }

  private async flush(force = false) {
    if (this.flushing) return;
    if (this.pending.length === 0) return;
    if (!force && this.pending.length < 1) return;

    this.flushing = true;
    const batch = [...this.pending];
    try {
      const sent = await this.onBatch(batch);
      if (sent) {
        this.pending = this.pending.filter(
          (point) => !batch.some((sentPoint) => sentPoint.dbId === point.dbId)
        );
        const ids = batch
          .map((point) => point.dbId)
          .filter((id): id is number => typeof id === 'number');
        await deletePoints(ids);
      }
    } finally {
      this.flushing = false;
    }
  }

  private clearTimers() {
    if (this.clockTimer) clearInterval(this.clockTimer);
    if (this.flushTimer) clearInterval(this.flushTimer);
    if (this.simulatorTimer) clearInterval(this.simulatorTimer);
    this.clockTimer = null;
    this.flushTimer = null;
    this.simulatorTimer = null;
  }

  private fail(message: string) {
    this.status = 'error';
    this.error = message;
    this.emit();
  }

  private emit() {
    this.onUpdate(this.snapshot());
  }
}
