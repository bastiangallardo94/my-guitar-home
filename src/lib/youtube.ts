/** Utilidades para la fuente opcional de YouTube (iframe + IFrame Player API). */

export interface YouTubePlayerLike {
  playVideo(): void;
  pauseVideo(): void;
  seekTo(seconds: number, allowSeekAhead: boolean): void;
  getCurrentTime(): number;
  getDuration(): number;
  getPlayerState(): number;
  setPlaybackRate?(rate: number): void;
  destroy?(): void;
}

export function parseYouTubeId(input: string): string | null {
  const raw = input.trim();
  if (!raw) return null;
  const valid = (id: string | null | undefined): string | null =>
    id && /^[A-Za-z0-9_-]{11}$/.test(id) ? id : null;
  if (/^[A-Za-z0-9_-]{11}$/.test(raw)) return raw;
  try {
    const url = new URL(/^https?:\/\//i.test(raw) ? raw : `https://${raw}`);
    const host = url.hostname.toLowerCase().replace(/^www\./, '').replace(/^m\./, '');
    if (host === 'youtu.be') {
      return valid(url.pathname.split('/').filter(Boolean)[0]);
    }
    if (host === 'youtube.com' || host === 'youtube-nocookie.com' || host.endsWith('.youtube.com')) {
      const v = url.searchParams.get('v');
      if (v) return valid(v);
      const parts = url.pathname.split('/').filter(Boolean);
      if (parts.length >= 2 && ['embed', 'shorts', 'live', 'v'].includes(parts[0])) {
        return valid(parts[1]);
      }
    }
  } catch {
    /* URL inválida */
  }
  return null;
}

let apiPromise: Promise<any> | null = null;

/** Carga la IFrame Player API de YouTube una sola vez (o usa window.YT si ya existe). */
export function loadYouTubeApi(): Promise<any> {
  const existing = typeof window !== 'undefined' ? (window as any).YT : undefined;
  if (existing?.Player) return Promise.resolve(existing);
  if (apiPromise) return apiPromise;
  apiPromise = new Promise((resolve, reject) => {
    const settle = () => {
      const yt = (window as any).YT;
      if (yt?.Player) resolve(yt);
      else {
        apiPromise = null;
        reject(new Error('La API de YouTube no está disponible.'));
      }
    };
    const previous = (window as any).onYouTubeIframeAPIReady;
    (window as any).onYouTubeIframeAPIReady = () => {
      try {
        if (typeof previous === 'function') previous();
      } catch {
        /* noop */
      }
      settle();
    };
    if (!document.querySelector('script[data-mgh-youtube]')) {
      const script = document.createElement('script');
      script.src = 'https://www.youtube.com/iframe_api';
      script.async = true;
      script.dataset.mghYoutube = 'true';
      script.onerror = () => {
        apiPromise = null;
        reject(new Error('No se pudo cargar youtube.com/iframe_api. Revisa la conexión a internet.'));
      };
      document.head.appendChild(script);
    }
    window.setTimeout(() => {
      if (!(window as any).YT?.Player) {
        apiPromise = null;
        reject(new Error('YouTube IFrame API no respondió a tiempo. Revisa la conexión a internet.'));
      }
    }, 12000);
  });
  return apiPromise;
}
