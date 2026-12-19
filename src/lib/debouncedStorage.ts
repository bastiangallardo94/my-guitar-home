/** Escrituras diferidas a localStorage para evitar serializar y bloquear el
 *  hilo principal en cada evento de un slider. Se vacían al ocultar/cerrar. */

interface PendingWrite {
  value: string;
  timer: number;
}

const pending = new Map<string, PendingWrite>();

export function setItemDebounced(key: string, value: string, delay = 120): void {
  if (typeof window === 'undefined') return;
  const previous = pending.get(key);
  if (previous) window.clearTimeout(previous.timer);
  const timer = window.setTimeout(() => {
    const entry = pending.get(key);
    pending.delete(key);
    if (!entry) return;
    try {
      window.localStorage.setItem(key, entry.value);
    } catch {
      /* almacenamiento no disponible */
    }
  }, delay);
  pending.set(key, { value, timer });
}

export function flushDebouncedStorage(key?: string): void {
  if (typeof window === 'undefined') return;
  const keys = key ? [key] : Array.from(pending.keys());
  for (const k of keys) {
    const entry = pending.get(k);
    if (!entry) continue;
    window.clearTimeout(entry.timer);
    pending.delete(k);
    try {
      window.localStorage.setItem(k, entry.value);
    } catch {
      /* almacenamiento no disponible */
    }
  }
}

if (typeof window !== 'undefined') {
  window.addEventListener('pagehide', () => flushDebouncedStorage());
  window.addEventListener('beforeunload', () => flushDebouncedStorage());
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') flushDebouncedStorage();
  });
}
