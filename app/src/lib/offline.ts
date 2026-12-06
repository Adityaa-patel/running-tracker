const DB_NAME = 'veloce-recorder';
const STORE = 'points';

export interface StoredPoint {
  dbId?: number;
  sessionId: string;
  lat: number;
  lng: number;
  elevation: number | null;
  recorded_at: string;
  speed_mps: number | null;
  accuracy_m: number | null;
  heart_rate: number | null;
  cadence: number | null;
  watts: number | null;
  temperature_c: number | null;
  battery_level: number | null;
}

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, 1);
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(STORE)) {
        const store = db.createObjectStore(STORE, { keyPath: 'dbId', autoIncrement: true });
        store.createIndex('sessionId', 'sessionId', { unique: false });
      }
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

export async function savePoint(point: StoredPoint): Promise<number | null> {
  try {
    const db = await openDb();
    return await new Promise((resolve, reject) => {
      const tx = db.transaction(STORE, 'readwrite');
      const request = tx.objectStore(STORE).add(point);
      request.onsuccess = () => resolve(Number(request.result));
      request.onerror = () => reject(request.error);
    });
  } catch {
    return null;
  }
}

export async function deletePoints(ids: number[]) {
  if (ids.length === 0) return;
  try {
    const db = await openDb();
    const tx = db.transaction(STORE, 'readwrite');
    const store = tx.objectStore(STORE);
    for (const id of ids) store.delete(id);
  } catch {
    // IndexedDB is a best-effort buffer. The in-memory queue still works.
  }
}

export async function pendingPoints(sessionId: string): Promise<StoredPoint[]> {
  try {
    const db = await openDb();
    return await new Promise((resolve, reject) => {
      const tx = db.transaction(STORE, 'readonly');
      const index = tx.objectStore(STORE).index('sessionId');
      const request = index.getAll(sessionId);
      request.onsuccess = () => resolve(request.result as StoredPoint[]);
      request.onerror = () => reject(request.error);
    });
  } catch {
    return [];
  }
}

export async function clearSessionPoints(sessionId: string) {
  try {
    const db = await openDb();
    const tx = db.transaction(STORE, 'readwrite');
    const index = tx.objectStore(STORE).index('sessionId');
    const request = index.openCursor(sessionId);
    request.onsuccess = () => {
      const cursor = request.result;
      if (cursor) {
        cursor.delete();
        cursor.continue();
      }
    };
  } catch {
    // Ignore private-mode failures.
  }
}
