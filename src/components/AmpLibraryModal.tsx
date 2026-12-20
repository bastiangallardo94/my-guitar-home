import { useEffect, useMemo, useRef, useState } from 'react';
import { useModalFocus } from '../lib/useModalFocus';
import { useI18n } from '../lib/i18n';
import {
  AMP_FAMILIES,
  loadAmpLibrary,
  type AmpLibraryItem,
  type AmpLibraryManifest,
} from '../lib/ampLibrary';

interface Props {
  busyId: string | null;
  error: string;
  onSelect: (item: AmpLibraryItem) => void;
  onClose: () => void;
}

/** Biblioteca incluida de 20 amplis NAM con sus gabinetes IR. */
export default function AmpLibraryModal({ busyId, error, onSelect, onClose }: Props) {
  const { t } = useI18n();
  const dialogRef = useRef<HTMLDivElement>(null);
  const [manifest, setManifest] = useState<AmpLibraryManifest | null>(null);
  const [loadError, setLoadError] = useState('');
  const [query, setQuery] = useState('');
  const [family, setFamily] = useState('all');

  useModalFocus(dialogRef, onClose);

  useEffect(() => {
    let cancelled = false;
    loadAmpLibrary()
      .then((data) => {
        if (!cancelled) setManifest(data);
      })
      .catch((err) => {
        if (!cancelled) setLoadError(String(err instanceof Error ? err.message : err));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const filtered = useMemo(() => {
    const amps = manifest?.amps ?? [];
    const q = query.trim().toLowerCase();
    return amps.filter((amp) => {
      if (family !== 'all' && amp.family !== family) return false;
      if (!q) return true;
      return (
        amp.name.toLowerCase().includes(q) ||
        amp.style.toLowerCase().includes(q) ||
        amp.description.toLowerCase().includes(q) ||
        amp.tags.some((tag) => tag.toLowerCase().includes(q))
      );
    });
  }, [manifest, query, family]);

  return (
    <div className="modal-overlay" role="presentation" onClick={onClose}>
      <div
        ref={dialogRef}
        className="quick-rig amp-library card"
        role="dialog"
        aria-modal="true"
        aria-labelledby="amp-library-title"
        tabIndex={-1}
        onClick={(e) => e.stopPropagation()}
      >
        <header className="quick-rig-head">
          <div>
            <span className="eyebrow">{t('Amplificadores + IR')}</span>
            <h2 id="amp-library-title">{t('Biblioteca de amplis')}</h2>
            <p className="hint">
              {t('20 amplis legendarios en NAM con su gabinete IR emparejado. Al elegir uno se cargan en los nodos Amp NAM y Cabinet IR de tu cadena.')}
            </p>
          </div>
          <button type="button" className="btn btn-ghost btn-sm" onClick={onClose}>
            ✕ {t('Cerrar')}
          </button>
        </header>

        <div className="amp-lib-tools">
          <input
            className="text-input amp-lib-search"
            type="search"
            value={query}
            placeholder={t('Buscar ampli, estilo o etiqueta…')}
            aria-label={t('Buscar ampli')}
            onChange={(e) => setQuery(e.target.value)}
          />
          <div className="amp-lib-filters" role="group" aria-label={t('Filtrar por carácter')}>
            {AMP_FAMILIES.map((f) => (
              <button
                key={f.id}
                type="button"
                className="mini-tool"
                aria-pressed={family === f.id}
                onClick={() => setFamily(f.id)}
              >
                {t(f.label)}
              </button>
            ))}
          </div>
        </div>

        {error && <div className="banner-error" role="alert">{t(error)}</div>}
        {loadError && (
          <div className="banner-error" role="alert">
            {t('No se pudo leer la biblioteca de amplis: {err}', { err: loadError })}
          </div>
        )}
        {!manifest && !loadError && <p className="hint">{t('Cargando biblioteca de amplis…')}</p>}

        {manifest && (
          <ul className="amp-lib-grid" aria-label={t('Amplis disponibles')}>
            {filtered.map((amp) => {
              const busy = busyId === amp.id;
              const anyBusy = busyId !== null;
              return (
                <li key={amp.id} className="amp-lib-card">
                  <div className="amp-lib-card-head">
                    <div>
                      <strong>{amp.name}</strong>
                      <small>{amp.style} · {t('captura de {author}', { author: amp.author })}</small>
                    </div>
                    <span className="chip chip-accent">{amp.irName}</span>
                  </div>
                  <p className="hint">{amp.description}</p>
                  <div className="amp-lib-tags">
                    {amp.tags.map((tag) => <span key={tag} className="chip">{tag}</span>)}
                  </div>
                  <div className="amp-lib-foot">
                    <span className="hint amp-lib-license">
                      NAM: {amp.ampLicense} · IR: {amp.irLicense}
                    </span>
                    <button
                      type="button"
                      className="btn btn-primary btn-sm"
                      disabled={anyBusy}
                      onClick={() => onSelect(amp)}
                    >
                      {busy ? t('Cargando…') : t('Usar ampli + IR')}
                    </button>
                  </div>
                </li>
              );
            })}
          </ul>
        )}
        {manifest && filtered.length === 0 && (
          <p className="hint">{t('Ningún ampli coincide con ese filtro.')}</p>
        )}

        <footer className="quick-rig-foot">
          <span className="hint">
            {t('Modelos NAM de la comunidad (NAM_models, GPL-3.0) e IRs de ToneTinkerer (MIT) y Jester Dyne (CC0).')}
          </span>
          <button type="button" className="btn btn-secondary btn-sm" onClick={onClose}>{t('Cerrar')}</button>
        </footer>
      </div>
    </div>
  );
}
