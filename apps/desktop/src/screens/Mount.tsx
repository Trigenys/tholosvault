import { useCallback, useEffect, useState } from "react";
import {
  archiveMount,
  archiveUnmount,
  errorMessage,
  mountReveal,
  mountsList,
  type DriverStatus,
  type MountInfo,
} from "../lib/api";

interface Props {
  /** Archive à ouvrir ; nul : seulement la liste des lecteurs ouverts. */
  path: string | null;
  /** État du composant d'ouverture (détecté par l'app) ; nul pendant la détection. */
  driver: DriverStatus | null;
  /** Relance la détection du composant d'ouverture. */
  onRetryDriver: () => void;
  onBack: () => void;
}

/** Lettres proposées sous Windows (A: à D: : disquettes et disque système). */
export const DRIVE_LETTERS = Array.from({ length: 22 }, (_, i) => `${String.fromCharCode(69 + i)}:`);

const nameOf = (p: string) => p.split(/[\\/]/).pop() ?? p;

/** Écran « Ouvrir comme un lecteur » (maquette, écran 7) : lecture seule, lecteurs ouverts, fermeture. */
export default function Mount({ path, driver, onRetryDriver, onBack }: Props) {
  const [mounts, setMounts] = useState<MountInfo[]>([]);
  const [letter, setLetter] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [closeError, setCloseError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const reload = useCallback(() => {
    mountsList()
      .then(setMounts)
      .catch((e) => setError(errorMessage(e)));
  }, []);

  useEffect(reload, [reload]);

  const windows = driver?.os === "windows";
  const explorer = windows ? "l'Explorateur" : "votre gestionnaire de fichiers";
  const ready = driver?.state === "ready";
  const current = path ? mounts.find((m) => m.path === path) : undefined;
  const used = new Set(mounts.map((m) => m.mountpoint.toUpperCase()));

  const open = async () => {
    if (!path) return;
    setBusy("open");
    setError(null);
    setNotice(null);
    try {
      const info = await archiveMount(path, windows && letter ? letter : null);
      setNotice(`${nameOf(info.path)} est ouverte sur ${info.mountpoint}, en lecture seule.`);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(null);
      reload();
    }
  };

  // « Afficher dans l'Explorateur » : seule l'archive est transmise, le côté Rust retrouve son lecteur.
  const reveal = async (m: MountInfo) => {
    setCloseError(null);
    try {
      await mountReveal(m.path);
    } catch (e) {
      setCloseError(errorMessage(e));
    }
  };

  const close = async (m: MountInfo) => {
    setBusy(m.path);
    setCloseError(null);
    setNotice(null);
    try {
      const out = await archiveUnmount(m.path);
      setNotice(out.message);
    } catch (e) {
      setCloseError(errorMessage(e));
    } finally {
      setBusy(null);
      reload();
    }
  };

  return (
    <section className="screen">
      <button type="button" className="back" onClick={onBack}>
        ← {path ? nameOf(path) : "Mes archives"}
      </button>
      <div className="titles">
        <h1>Ouvrir comme un lecteur</h1>
        <span className="lead">
          L'archive apparaît dans {explorer} comme une clé USB : vous ouvrez vos fichiers directement, sans rien
          extraire.
        </span>
      </div>

      {notice && (
        <div role="status" className="notice ok">
          <span className="dot ok" aria-hidden="true" />
          <span className="grow">{notice}</span>
        </div>
      )}

      {driver && !ready && (
        <div role="alert" className="notice bad stacked">
          <strong>{driver.message}</strong>
          {driver.install_hint && <span className="soft-bad">{driver.install_hint}</span>}
          {driver.install_url && <span className="mono">{driver.install_url}</span>}
          {driver.state === "missing" && (
            <div>
              <button type="button" onClick={onRetryDriver}>
                Relancer la détection
              </button>
            </div>
          )}
        </div>
      )}

      <div className="split">
        {path && (
          <section aria-label={`Ouvrir ${nameOf(path)}`} className="panel open-card">
            <h2>Ouvrir {nameOf(path)}</h2>
            {windows && (
              <div className="field-inline spread">
                <label htmlFor="mount-letter">Lettre du lecteur</label>
                <select
                  id="mount-letter"
                  value={letter}
                  onChange={(e) => setLetter(e.target.value)}
                  disabled={!!current}
                >
                  <option value="">Automatique</option>
                  {DRIVE_LETTERS.filter((l) => !used.has(l)).map((l) => (
                    <option key={l} value={l}>
                      {l}
                    </option>
                  ))}
                </select>
              </div>
            )}
            <label className="check-line">
              <input type="checkbox" checked readOnly disabled />
              <span>
                Lecture seule
                <span className="hint">Vos fichiers peuvent être lus et copiés, pas modifiés.</span>
              </span>
            </label>
            {current ? (
              <p className="muted small">Déjà ouverte sur {current.mountpoint}.</p>
            ) : (
              <button
                type="button"
                className="primary"
                onClick={open}
                disabled={!ready || busy !== null}
                title={driver && !ready ? driver.message : undefined}
              >
                {busy === "open" ? "Ouverture…" : windows && letter ? `Ouvrir sur ${letter}` : "Ouvrir"}
              </button>
            )}
            {error && (
              <p role="alert" className="banner">
                {error}
              </p>
            )}
          </section>
        )}

        <div className="column">
          <section aria-label="Ouvertes en ce moment" className="panel side">
            <h2>Ouvertes en ce moment</h2>
            {mounts.length === 0 && <span className="muted small">Aucune archive n'est ouverte comme un lecteur.</span>}
            {mounts.map((m) => (
              <div key={m.path} className="mount-row">
                <span className="mount-name">
                  <strong>
                    {nameOf(m.path)} sur {m.mountpoint}
                  </strong>
                  <span className="good-text small">
                    <span className="dot ok" aria-hidden="true" /> Fonctionne normalement
                  </span>
                </span>
                <button type="button" onClick={() => reveal(m)} disabled={busy === m.path}>
                  Afficher dans {explorer}
                </button>
                <button type="button" onClick={() => close(m)} disabled={busy !== null}>
                  {busy === m.path ? "Fermeture…" : "Fermer"}
                </button>
              </div>
            ))}
            {closeError && (
              <p role="alert" className="banner">
                {closeError}
              </p>
            )}
          </section>
          <div className="help-box">
            <strong>Impossible de fermer ?</strong>
            <span>
              Un programme utilise encore le lecteur (un jeu ou une fenêtre de {explorer}, par exemple) : fermez-le,
              puis réessayez.
            </span>
          </div>
        </div>
      </div>

      {driver?.detail && (
        <details className="tech">
          <summary>Détails techniques</summary>
          <span className="mono">{driver.detail}</span>
        </details>
      )}
    </section>
  );
}
