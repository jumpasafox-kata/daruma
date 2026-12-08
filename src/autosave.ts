// Autosave: the current song is written to IndexedDB a moment after every edit,
// so a closed window, a crashed audio host or a reload does not lose the work.
//
// IndexedDB rather than localStorage because a project with samples inside it
// is megabytes, and localStorage tops out at a few. Every failure here is
// swallowed: an autosave that cannot be written must never interrupt playing.

const DB_NAME = 'daruma';
const DB_VERSION = 1;
const STORE = 'recovery';
const KEY = 'session';

export interface Recovery {
  /** The project JSON, exactly as Save would write it (samples included). */
  json: string;
  savedAt: number;
  title: string;
}

function openDb(): Promise<IDBDatabase | null> {
  return new Promise((resolve) => {
    if (typeof indexedDB === 'undefined') {
      resolve(null);
      return;
    }
    let req: IDBOpenDBRequest;
    try {
      req = indexedDB.open(DB_NAME, DB_VERSION);
    } catch {
      resolve(null);
      return;
    }
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(STORE)) db.createObjectStore(STORE);
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => resolve(null);
    req.onblocked = () => resolve(null);
  });
}

async function withStore<T>(
  mode: IDBTransactionMode,
  run: (store: IDBObjectStore) => IDBRequest<T>,
): Promise<T | null> {
  const db = await openDb();
  if (!db) return null;
  return new Promise((resolve) => {
    try {
      const tx = db.transaction(STORE, mode);
      const req = run(tx.objectStore(STORE));
      req.onsuccess = () => resolve(req.result ?? null);
      req.onerror = () => resolve(null);
      tx.oncomplete = () => db.close();
      tx.onabort = () => db.close();
    } catch {
      db.close();
      resolve(null);
    }
  });
}

export async function writeRecovery(rec: Recovery): Promise<boolean> {
  const ok = await withStore('readwrite', (store) => store.put(rec, KEY));
  return ok !== null;
}

export async function readRecovery(): Promise<Recovery | null> {
  const rec = await withStore<Recovery>('readonly', (store) => store.get(KEY));
  if (!rec || typeof rec.json !== 'string' || !rec.json) return null;
  return rec;
}

export async function clearRecovery(): Promise<void> {
  await withStore('readwrite', (store) => store.delete(KEY));
}
