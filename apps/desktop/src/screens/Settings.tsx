import { useCallback, useEffect, useRef, useState } from "react";
import {
  diagnosticsExport,
  diagnosticsReport,
  errorMessage,
  historyList,
  pickDiagnosticDestination,
  settingsGet,
  settingsUpdate,
  type DiagnosticExport,
  type DriverStatus,
  type HistoryEntry,
  type Settings as SettingsData,
  type Speed,
  type UpdateCheck,
} from "../lib/api";
import { formatBytes } from "../lib/format";
import { DRIVE_LETTERS } from "./Mount";

interface Props {
  /** Version de l'app (`app_info`), affichée sous « Vie privée et mises à jour ». */
  version: string | null;
  /** Recherche de mise à jour faite au démarrage (`null` : pas faite, ou réglage décoché). */
  update?: UpdateCheck | null;
  updateError?: string | null;
  /** État du composant d'ouverture, détecté par l'app. */
  driver: DriverStatus | null;
  driverError: string | null;
  /** « Vérifier » : relance la détection du composant d'ouverture. */
  onCheckDriver: () => void;
  /** Arrivée par « Aide et support » : la section d'aide est mise en avant. */
  focusHelp?: boolean;
}

/** Choix « Vitesse » de la maquette (écran 8, section « Performances »). */
const SPEEDS: { value: Speed; label: string }[] = [
  { value: "auto", label: "Automatique" },
  { value: "economy", label: "Économiser l’ordinateur" },
  { value: "fastest", label: "Le plus vite possible" },
];

/** Nombre d'entrées lues pour composer l'historique du jour. */
const HISTORY_LIMIT = 200;

/** Vrai si `at` (secondes Unix) tombe le même jour local que `now`. */
export function isSameDay(at: number, now: Date = new Date()): boolean {
  const d = new Date(at * 1000);
  return d.getFullYear() === now.getFullYear() && d.getMonth() === now.getMonth() && d.getDate() === now.getDate();
}

/** Heure locale « 16:42 ». */
function clock(at: number): string {
  const d = new Date(at * 1000);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/** Libellé de l'état du composant d'ouverture (vocabulaire de la maquette). */
function driverLabel(driver: DriverStatus | null, error: string | null): string {
  if (error) return `Détection impossible : ${error}`;
  if (!driver) return "Détection en cours…";
  if (driver.state === "ready") return `Composant ${driver.driver ?? "d'ouverture"} installé et prêt`;
  if (driver.state === "missing") return `Composant ${driver.driver ?? "d'ouverture"} à installer`;
  return "Ouverture comme lecteur indisponible sur ce système";
}

/** Écran « Réglages et aide » (maquette, écran 8). */
/** Ligne de version de la maquette : « Version 0.1.0 · à jour ». */
export function versionLine(version: string | null, update: UpdateCheck | null | undefined): string {
  if (!version) return "Version inconnue";
  if (update?.state === "up_to_date") return `Version ${version} · à jour`;
  if (update?.state === "available") return `Version ${version} · version ${update.latest} disponible`;
  return `Version ${version}`;
}

export default function Settings({ version, update, updateError, driver, driverError, onCheckDriver, focusHelp }: Props) {
  const [settings, setSettings] = useState<SettingsData | null>(null);
  const [settingsError, setSettingsError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [history, setHistory] = useState<HistoryEntry[] | null>(null);
  const [historyError, setHistoryError] = useState<string | null>(null);
  const [preview, setPreview] = useState<string | null>(null);
  const [exported, setExported] = useState<DiagnosticExport | null>(null);
  const [diagError, setDiagError] = useState<string | null>(null);
  const [askDest, setAskDest] = useState(false);
  const [typedDest, setTypedDest] = useState("");
  const [exporting, setExporting] = useState(false);
  const helpRef = useRef<HTMLElement>(null);

  useEffect(() => {
    settingsGet()
      .then(setSettings)
      .catch((e) => setSettingsError(errorMessage(e)));
    historyList(HISTORY_LIMIT)
      .then(setHistory)
      .catch((e) => setHistoryError(errorMessage(e)));
  }, []);

  useEffect(() => {
    if (focusHelp) helpRef.current?.scrollIntoView?.({ block: "start" });
  }, [focusHelp]);

  /** Enregistre un changement ; l'écran montre ce que le cœur a réellement enregistré. */
  const save = async (patch: Partial<SettingsData>) => {
    if (!settings) return;
    setSaving(true);
    try {
      setSettings(await settingsUpdate({ ...settings, ...patch }));
      setSettingsError(null);
    } catch (e) {
      setSettingsError(errorMessage(e));
    } finally {
      setSaving(false);
    }
  };

  const exportTo = useCallback(async (dest: string) => {
    setExporting(true);
    setDiagError(null);
    try {
      setExported(await diagnosticsExport(dest));
      setAskDest(false);
    } catch (e) {
      setDiagError(errorMessage(e));
    } finally {
      setExporting(false);
    }
  }, []);

  const createFile = async () => {
    let dest: string | null;
    try {
      dest = await pickDiagnosticDestination();
    } catch {
      // Sans dialogue système (environnement sans bureau), on propose de saisir le chemin.
      setAskDest(true);
      return;
    }
    if (dest) await exportTo(dest);
  };

  const showContent = async () => {
    if (preview !== null) {
      setPreview(null);
      return;
    }
    setDiagError(null);
    try {
      setPreview(JSON.stringify(await diagnosticsReport(), null, 2));
    } catch (e) {
      setDiagError(errorMessage(e));
    }
  };

  const today = (history ?? []).filter((h) => isSameDay(h.at)).reverse();

  return (
    <section className="screen">
      <header className="screen-header">
        <div className="titles">
          <h1>Réglages</h1>
        </div>
      </header>

      <div className="split">
        <div className="column">
          <section className="panel" aria-labelledby="settings-driver">
            <h2 id="settings-driver">Ouverture comme lecteur</h2>
            <div className="mount-row">
              <span className={`dot ${driver?.state === "ready" ? "ok" : driver || driverError ? "bad" : ""}`} aria-hidden="true" />
              <span className="grow" role="status">
                {driverLabel(driver, driverError)}
              </span>
              <button type="button" onClick={onCheckDriver}>
                Vérifier
              </button>
            </div>
            {driver && driver.state !== "ready" && (
              <p className="muted small">
                {driver.install_hint ?? driver.message}
                {driver.install_url && (
                  <>
                    {" "}
                    Page officielle : <span className="mono">{driver.install_url}</span>
                  </>
                )}
              </p>
            )}
            {/* Lettres de lecteur : Windows seulement (ailleurs, l'archive s'ouvre dans un dossier). */}
            {driver?.os === "windows" && (
              <div className="field-inline spread">
                <label htmlFor="settings-letter">Lettre proposée</label>
                <select
                  id="settings-letter"
                  value={settings?.preferred_drive_letter ?? ""}
                  disabled={!settings || saving}
                  onChange={(e) => save({ preferred_drive_letter: e.target.value || null })}
                >
                  <option value="">La première libre</option>
                  {DRIVE_LETTERS.map((l) => (
                    <option key={l} value={l}>
                      {l}
                    </option>
                  ))}
                </select>
              </div>
            )}
          </section>

          <section className="panel" aria-labelledby="settings-performance">
            <h2 id="settings-performance">Performances</h2>
            <div className="field-inline spread">
              <label htmlFor="settings-speed">
                <span className="label-main">Vitesse</span>
                <span className="hint">L’app s’adapte à votre ordinateur.</span>
              </label>
              <select
                id="settings-speed"
                value={settings?.speed ?? "auto"}
                disabled={!settings || saving}
                onChange={(e) => save({ speed: e.target.value as Speed })}
              >
                {SPEEDS.map((s) => (
                  <option key={s.value} value={s.value}>
                    {s.label}
                  </option>
                ))}
              </select>
            </div>
          </section>

          <section className="panel" aria-labelledby="settings-privacy">
            <h2 id="settings-privacy">Vie privée et mises à jour</h2>
            <label className="check-line">
              <input
                type="checkbox"
                checked={settings?.usage_statistics ?? false}
                disabled={!settings || saving}
                onChange={(e) => save({ usage_statistics: e.target.checked })}
              />
              <span>
                Aider à améliorer l'app en envoyant des statistiques anonymes
                <span className="hint">Désactivé par défaut. Jamais vos noms de fichiers ni leur contenu.</span>
              </span>
            </label>
            <label className="check-line">
              <input
                type="checkbox"
                checked={settings?.check_updates_at_startup ?? true}
                disabled={!settings || saving}
                onChange={(e) => save({ check_updates_at_startup: e.target.checked })}
              />
              <span>Chercher les mises à jour au démarrage</span>
            </label>
            {settingsError && (
              <p role="alert" className="error">
                {settingsError}
              </p>
            )}
            <span className="muted small" role="status" aria-label="Version de l'app">
              {versionLine(version, update)}
            </span>
            {update?.state === "available" && (
              <p className="soft small">
                Téléchargez-la sur la page de la version : <span className="mono">{update.release_url}</span>
              </p>
            )}
            {updateError && <p className="muted small">Mises à jour : {updateError}</p>}
          </section>
        </div>

        <section className="panel side help-panel" aria-label="Aide et support" ref={helpRef}>
          <h2>Aide et support</h2>
          <div className="diag-box">
            <strong>Un problème ? Créez un fichier de diagnostic</strong>
            <span className="soft small">
              Il décrit ce qui s'est passé pour que le support puisse vous aider. Il ne contient jamais vos
              fichiers ni vos mots de passe. Vous pouvez le relire avant de l'envoyer.
            </span>
            <div className="actions-row">
              <button type="button" className="primary" disabled={exporting} onClick={createFile}>
                {exporting ? "Enregistrement…" : "Créer le fichier"}
              </button>
              <button type="button" aria-expanded={preview !== null} onClick={showContent}>
                {preview !== null ? "Masquer le contenu" : "Voir le contenu"}
              </button>
            </div>
            {askDest && (
              <form
                className="toolbar"
                onSubmit={(e) => {
                  e.preventDefault();
                  if (typedDest.trim()) void exportTo(typedDest.trim());
                }}
              >
                <input
                  type="text"
                  className="grow"
                  placeholder="Chemin du fichier, par exemple /home/vous/tholosvault-diagnostic.json"
                  aria-label="Emplacement du fichier de diagnostic"
                  value={typedDest}
                  onChange={(e) => setTypedDest(e.target.value)}
                />
                <button type="submit" disabled={!typedDest.trim() || exporting}>
                  Enregistrer
                </button>
              </form>
            )}
            {exported && (
              <p role="status" className="good-text small">
                Fichier enregistré ({formatBytes(exported.bytes)}) : <span className="mono">{exported.path}</span>
              </p>
            )}
            {diagError && (
              <p role="alert" className="error small">
                {diagError}
              </p>
            )}
            {preview !== null && (
              <pre className="diag-preview" aria-label="Contenu du fichier de diagnostic" tabIndex={0}>
                {preview}
              </pre>
            )}
          </div>

          <details open className="history">
            <summary>Historique d'aujourd'hui</summary>
            {historyError ? (
              <p role="alert" className="error small">
                {historyError}
              </p>
            ) : history === null ? (
              <p className="muted small">Chargement…</p>
            ) : today.length === 0 ? (
              <p className="muted small">Rien pour l'instant aujourd'hui.</p>
            ) : (
              <ul aria-label="Historique d'aujourd'hui">
                {today.map((h, i) => (
                  <li key={`${h.at}-${i}`} className={h.ok ? undefined : "bad-text"}>
                    <span className="muted">{clock(h.at)}</span> {h.name} · {h.message}
                  </li>
                ))}
              </ul>
            )}
          </details>
        </section>
      </div>
    </section>
  );
}
