import { useRef, useState } from "react";
import {
  archiveCreate,
  archiveCreateCancel,
  errorMessage,
  folderStats,
  pickArchiveDestination,
  pickFolder,
  type ContentProfile,
  type CreatedArchive,
  type CreateEvent,
  type CreateStep,
  type FolderStats,
} from "../lib/api";
import { formatBytes, formatDuration, savedPercent } from "../lib/format";

interface Props {
  /** Ouvre le contenu de l'archive créée. */
  onOpen: (path: string) => void;
}

// Étapes, libellés et choix : docs/produit/maquette-desktop.md (écran 3).
const STEPS = ["Contenu", "Type de contenu", "Réserve de secours", "Récapitulatif"] as const;

const PROFILES: { id: ContentProfile; label: string; text: string }[] = [
  { id: "mixed", label: "Un peu de tout", text: "Le bon choix si vous hésitez." },
  {
    id: "documents",
    label: "Documents",
    text: "Textes, tableurs, code : ils se compressent très bien, la création prend un peu plus de temps.",
  },
  {
    id: "compressed",
    label: "Photos, vidéos, musique, jeux",
    text: "Déjà compressés : la création va vite, les fichiers en double ne sont gardés qu'une fois.",
  },
];

const RESERVES: { percent: number; label: string; text: string }[] = [
  { percent: 3, label: "3 %", text: "Légère : protège contre de petits accidents." },
  { percent: 5, label: "5 % (recommandé)", text: "Le bon équilibre entre place et protection." },
  { percent: 10, label: "10 %", text: "Renforcée : pour un disque ancien ou des fichiers précieux." },
];

// Étapes de la création telles que le cœur les annonce ; lecture, découpage et
// compression se font en un seul passage (maquette : « Création en cours »).
const CREATE_STEPS: Record<CreateStep, string> = {
  reading: "Lecture et compression",
  tables: "Rangement des fichiers",
  reserve: "Réserve de secours",
  finishing: "Finalisation",
};

/** Avancement affiché pendant la création. */
interface Progress {
  steps: CreateStep[];
  current: CreateStep;
  bytesDone: number;
  bytes: number;
  startedAt: number;
  now: number;
}

/** Applique un événement du cœur à l'avancement affiché. */
export function applyCreateEvent(p: Progress | null, e: CreateEvent, now: number): Progress | null {
  switch (e.event) {
    case "started":
      return { steps: e.steps, current: e.steps[0] ?? "reading", bytesDone: 0, bytes: e.bytes, startedAt: now, now };
    case "progress":
      return p && { ...p, current: "reading", bytesDone: e.bytes_done, bytes: e.bytes, now };
    case "step":
      return p && { ...p, current: e.step, bytesDone: p.bytes, now };
    default:
      return p;
  }
}

/** « encore 7 min environ » pendant la lecture, d'après le débit observé ; vide sinon. */
export function remainingText(p: Progress): string {
  if (p.current !== "reading" || p.bytesDone <= 0 || p.bytesDone >= p.bytes) return "";
  const elapsed = p.now - p.startedAt;
  if (elapsed < 2000) return "";
  const left = (elapsed * (p.bytes - p.bytesDone)) / p.bytesDone;
  return left < 1000 ? "presque fini" : `encore ${formatDuration(left)} environ`;
}

/** Chemin proposé par défaut : un fichier `.vault` à côté du dossier choisi. */
export function defaultDestination(source: string): string {
  return `${source.replace(/[\\/]+$/, "")}.vault`;
}

/** Dernier élément d'un chemin, quel que soit le séparateur. */
function baseName(path: string): string {
  const parts = path.replace(/[\\/]+$/, "").split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

/** Écran « Nouvelle archive » : assistant en 4 étapes (maquette, écran 3). */
export default function NewArchive({ onOpen }: Props) {
  const [step, setStep] = useState(0);
  const [source, setSource] = useState("");
  const [typedSource, setTypedSource] = useState("");
  const [askSource, setAskSource] = useState(false);
  const [stats, setStats] = useState<FolderStats | null>(null);
  const [profile, setProfile] = useState<ContentProfile>("mixed");
  const [reserve, setReserve] = useState(5);
  const [dest, setDest] = useState("");
  // Vrai quand le dialogue système a déjà fait confirmer un remplacement.
  const [confirmed, setConfirmed] = useState(false);
  const [exists, setExists] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [created, setCreated] = useState<CreatedArchive | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [stopping, setStopping] = useState(false);
  const [stopped, setStopped] = useState(false);
  const runningDest = useRef("");

  const chooseSource = async (path: string) => {
    setError(null);
    try {
      const s = await folderStats(path);
      setSource(path);
      setStats(s);
      setDest(defaultDestination(path));
      setConfirmed(false);
      setExists(false);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const browseSource = async () => {
    let path: string | null;
    try {
      path = await pickFolder();
    } catch {
      // Sans sélecteur système (environnement sans bureau), on propose de coller le chemin.
      setAskSource(true);
      return;
    }
    if (path) await chooseSource(path);
  };

  const browseDest = async () => {
    try {
      const path = await pickArchiveDestination(dest || `${baseName(source)}.vault`);
      if (path) {
        setDest(path);
        setConfirmed(true);
        setExists(false);
      }
    } catch {
      // Pas de dialogue : le champ texte reste disponible.
    }
  };

  const create = async (replace: boolean) => {
    const target = dest.trim();
    runningDest.current = target;
    setBusy(true);
    setError(null);
    setStopped(false);
    setStopping(false);
    setProgress(null);
    try {
      const result = await archiveCreate(
        { source, dest: target, profile, reservePercent: reserve, replace },
        (e) => setProgress((p) => applyCreateEvent(p, e, Date.now())),
      );
      if (result) setCreated(result);
      else setStopped(true);
    } catch (e) {
      const message = errorMessage(e);
      setExists(message.includes("existe déjà"));
      setError(message);
    } finally {
      setBusy(false);
      setProgress(null);
    }
  };

  const stop = async () => {
    setStopping(true);
    try {
      await archiveCreateCancel(runningDest.current);
    } catch (e) {
      setStopping(false);
      setError(errorMessage(e));
    }
  };

  const restart = () => {
    setStep(0);
    setSource("");
    setTypedSource("");
    setStats(null);
    setProfile("mixed");
    setReserve(5);
    setDest("");
    setConfirmed(false);
    setExists(false);
    setError(null);
    setCreated(null);
    setStopped(false);
  };

  if (created) {
    const saved = savedPercent({ archive_bytes: created.archive_bytes, logical_bytes: created.input_bytes });
    return (
      <section className="screen">
        <header className="screen-header">
          <div className="titles">
            <h1>Votre archive est prête</h1>
            <span className="lead">{created.item.name} a été ajoutée à Mes archives.</span>
          </div>
        </header>
        <div className="cards">
          <div className="card">
            <span className="label">Taille</span>
            <strong>
              {formatBytes(created.archive_bytes)}{" "}
              <span className="muted">au lieu de {formatBytes(created.input_bytes)}</span>
            </strong>
          </div>
          <div className="card">
            <span className="label">Place gagnée</span>
            <strong className="good">{saved === null ? "—" : `${saved} %`}</strong>
          </div>
          <div className="card">
            <span className="label">Fichiers</span>
            <strong>{created.files.toLocaleString("fr-FR")}</strong>
          </div>
          <div className="card">
            <span className="label">Protection</span>
            <strong className="small">Réserve de secours de {reserve} %</strong>
          </div>
        </div>
        <div className="wizard-actions">
          <button type="button" onClick={restart}>
            Créer une autre archive
          </button>
          <button type="button" className="primary" onClick={() => onOpen(created.item.path)}>
            Voir le contenu
          </button>
        </div>
      </section>
    );
  }

  const canNext = step === 0 ? stats !== null && stats.files > 0 : true;

  return (
    <section className="screen">
      <header className="screen-header">
        <div className="titles">
          <h1>Nouvelle archive</h1>
          <span className="lead">
            Transformez un dossier en un seul fichier qui prend moins de place et s'ouvre comme une clé USB.
          </span>
        </div>
      </header>

      <ol className="steps" aria-label="Étapes">
        {STEPS.map((label, i) => (
          <li key={label} aria-current={i === step ? "step" : undefined} className={i < step ? "done" : undefined}>
            <span className="step-num">{i + 1}</span>
            {label}
          </li>
        ))}
      </ol>

      {error && (
        <p role="alert" className="banner">
          {error}
        </p>
      )}

      <div className="wizard-body">
        {step === 0 && (
          <>
            <h2>Quel dossier voulez-vous archiver ?</h2>
            <div className="toolbar">
              <button type="button" onClick={browseSource}>
                Choisir un dossier…
              </button>
              {source && (
                <span className="mono grow" title={source}>
                  {source}
                </span>
              )}
            </div>
            {askSource && (
              <form
                className="toolbar"
                onSubmit={(e) => {
                  e.preventDefault();
                  if (typedSource.trim()) void chooseSource(typedSource.trim());
                }}
              >
                <input
                  type="text"
                  className="grow"
                  placeholder="Collez le chemin du dossier à archiver"
                  aria-label="Chemin du dossier"
                  value={typedSource}
                  onChange={(e) => setTypedSource(e.target.value)}
                />
                <button type="submit" disabled={!typedSource.trim()}>
                  Utiliser ce dossier
                </button>
              </form>
            )}
            {stats && (
              <p className={stats.files > 0 ? "muted" : "error"}>
                {stats.files > 0
                  ? `${stats.files.toLocaleString("fr-FR")} fichier${stats.files > 1 ? "s" : ""} · ${formatBytes(stats.bytes)}`
                  : "Ce dossier ne contient aucun fichier à archiver."}
              </p>
            )}
          </>
        )}

        {step === 1 && (
          <fieldset className="choices">
            <legend>Que contient ce dossier ?</legend>
            {PROFILES.map((p) => (
              <label key={p.id} className="choice">
                <input
                  type="radio"
                  name="profile"
                  value={p.id}
                  checked={profile === p.id}
                  onChange={() => setProfile(p.id)}
                />
                <span>
                  <strong>{p.label}</strong>
                  <span className="muted">{p.text}</span>
                </span>
              </label>
            ))}
          </fieldset>
        )}

        {step === 2 && (
          <fieldset className="choices">
            <legend>Quelle réserve de secours ?</legend>
            <p className="muted">
              Une petite part de l'archive sert à réparer seule des parties abîmées, sans autre copie.
            </p>
            {RESERVES.map((r) => (
              <label key={r.percent} className="choice">
                <input
                  type="radio"
                  name="reserve"
                  value={r.percent}
                  checked={reserve === r.percent}
                  onChange={() => setReserve(r.percent)}
                />
                <span>
                  <strong>{r.label}</strong>
                  <span className="muted">{r.text}</span>
                </span>
              </label>
            ))}
          </fieldset>
        )}

        {step === 3 && stats && (
          <>
            <h2>Ce que vous obtiendrez</h2>
            <ul className="recap">
              <li>
                Un seul fichier avec vos {stats.files.toLocaleString("fr-FR")} fichier{stats.files > 1 ? "s" : ""} (
                {formatBytes(stats.bytes)}), qui s'ouvre comme une clé USB.
              </li>
              <li>Les fichiers en double ne sont gardés qu'une fois.</li>
              <li>Type de contenu : {PROFILES.find((p) => p.id === profile)!.label}.</li>
              <li>
                Réserve de secours de {reserve} % : l'archive peut réparer seule de petites parties abîmées.
              </li>
              <li>Votre dossier d'origine n'est pas modifié.</li>
            </ul>
            <div className="toolbar">
              <input
                type="text"
                className="grow"
                aria-label="Emplacement de l'archive"
                value={dest}
                onChange={(e) => {
                  setDest(e.target.value);
                  setConfirmed(false);
                  setExists(false);
                }}
              />
              <button type="button" onClick={browseDest}>
                Changer l'emplacement…
              </button>
            </div>
          </>
        )}
      </div>

      {busy && (
        <section className="create-progress" aria-label="Création en cours">
          <div className="create-progress-head">
            <strong className="grow">Création en cours</strong>
            <span className="muted">{progress ? remainingText(progress) : ""}</span>
            <button type="button" disabled={stopping} onClick={stop}>
              {stopping ? "Arrêt demandé…" : "Arrêter"}
            </button>
          </div>
          {progress ? (
            <ol className="create-stages" aria-label="Étapes de la création">
              {progress.steps.map((s) => {
                const index = progress.steps.indexOf(s);
                const currentIndex = progress.steps.indexOf(progress.current);
                const done = index < currentIndex;
                const active = index === currentIndex;
                const percent =
                  active && s === "reading" && progress.bytes > 0
                    ? Math.min(100, Math.floor((progress.bytesDone / progress.bytes) * 100))
                    : null;
                const fill = done ? 100 : active ? (percent ?? 50) : 0;
                return (
                  <li key={s} className={done ? "done" : active ? "active" : undefined} aria-current={active ? "step" : undefined}>
                    <span
                      className="stage-bar"
                      role="progressbar"
                      aria-label={CREATE_STEPS[s]}
                      aria-valuemin={0}
                      aria-valuemax={100}
                      aria-valuenow={done ? 100 : (percent ?? undefined)}
                      style={{ ["--fill" as string]: `${fill}%` }}
                    />
                    {active ? (
                      <strong>
                        {CREATE_STEPS[s]}
                        {percent !== null ? `\u00a0${percent}\u00a0%` : "…"}
                      </strong>
                    ) : (
                      <span>
                        {CREATE_STEPS[s]}
                        {done ? " ✓" : ""}
                      </span>
                    )}
                  </li>
                );
              })}
            </ol>
          ) : (
            <p className="muted">Préparation…</p>
          )}
          <p className="muted small">
            {stopping
              ? "L'arrêt prend effet dès la fin du passage en cours. Rien ne sera créé ni remplacé."
              : "Votre dossier d'origine n'est ni modifié ni supprimé. Si vous arrêtez, rien n'est créé ni remplacé."}
          </p>
        </section>
      )}

      {stopped && !busy && (
        <p role="status" className="notice">
          Création arrêtée : aucun fichier n'a été créé ni remplacé. Vous pouvez la relancer quand vous voulez.
        </p>
      )}

      <div className="wizard-actions">
        {step > 0 && (
          <button type="button" disabled={busy} onClick={() => setStep(step - 1)}>
            Retour
          </button>
        )}
        {step < STEPS.length - 1 ? (
          <button type="button" className="primary" disabled={!canNext} onClick={() => setStep(step + 1)}>
            Continuer
          </button>
        ) : exists ? (
          <button type="button" className="primary" disabled={busy} onClick={() => create(true)}>
            Remplacer le fichier existant
          </button>
        ) : (
          <button type="button" className="primary" disabled={busy || !dest.trim()} onClick={() => create(confirmed)}>
            Créer l'archive
          </button>
        )}
      </div>
    </section>
  );
}
