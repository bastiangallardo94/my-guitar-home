export interface AmpLibraryIr {
  id: string;
  name: string;
  desc: string;
  file: string;
  source: string;
  license: string;
  sha256: string;
}

export interface AmpLibraryItem {
  id: string;
  name: string;
  style: string;
  description: string;
  tags: string[];
  family: string;
  amp: string;
  ampSource: string;
  author: string;
  /** Ajuste de nivel medido para emparejar el volumen entre capturas. */
  levelDb: number;
  ir: string;
  irId: string;
  irName: string;
  ampLicense: string;
  irLicense: string;
  sha256: string;
}

export interface AmpLibraryManifest {
  version: number;
  source: { nam: string; ir: string };
  irs: Record<string, AmpLibraryIr>;
  amps: AmpLibraryItem[];
}

export const AMP_FAMILIES: { id: string; label: string }[] = [
  { id: 'all', label: 'Todos' },
  { id: 'clean', label: 'Clean' },
  { id: 'crunch', label: 'Crunch' },
  { id: 'high-gain', label: 'Alta ganancia' },
  { id: 'lead', label: 'Lead' },
];

let manifestPromise: Promise<AmpLibraryManifest> | null = null;

/** Carga perezosa del manifiesto de la biblioteca incluida en /amps. */
export function loadAmpLibrary(): Promise<AmpLibraryManifest> {
  if (!manifestPromise) {
    manifestPromise = fetch('/amps/manifest.json')
      .then((res) => {
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        return res.json() as Promise<AmpLibraryManifest>;
      })
      .catch((err) => {
        manifestPromise = null;
        throw err;
      });
  }
  return manifestPromise;
}

/** Descarga un .nam o .wav de la biblioteca como bytes para el motor. */
export async function fetchAmpAsset(relPath: string): Promise<Uint8Array> {
  const res = await fetch(`/amps/${relPath}`);
  if (!res.ok) throw new Error(`HTTP ${res.status} al leer ${relPath}`);
  return new Uint8Array(await res.arrayBuffer());
}
