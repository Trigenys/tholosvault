import { useEffect, useMemo, useState } from "react";
import {
  archiveExtract,
  archiveExtractCancel,
  archiveOverview,
  errorMessage,
  libraryList,
  listEntries,
  pickExtractFolder,
  type ArchiveOverview,
  type EntryRow,
  type ExtractEvent,
  type ExtractReport,
  type LibraryItem,
} from "../lib/api";
import { formatBytes, formatReserve, formatSaved } from "../lib/format";
import { lastCheckText, statusPill } from "../lib/health";
import { buildTree, type TreeNode } from "../lib/tree";

interface Props {
  path: string;
  onBack: () => void;
  /** Ouvre l'écran « Contrôler l'archive » (bouton « Contrôler » et onglet « État de santé »). */
  onCheck: (path: string) => void;
  /** Ouvre l'écran « Ouvrir comme un lecteur ». */
  onMount: (path: string) => void;
}

/** Avancement d'une extraction, recomposé depuis les événements. */
interface ExtractProgress {
  filesDone: number;
  filesTotal: number;
  bytesDone: number;
  bytesTotal: number;
  current: string;
}

/** Issue de la dernière extraction, affichée sous l'en-tête. */
type ExtractOutcome = { kind: "done"; report: ExtractReport } | { kind: "stopped" } | { kind: "error"; message: string };

function percentOf(p: ExtractProgress): number {
  return p.bytesTotal > 0 ? Math.min(100, Math.floor((p.bytesDone / p.bytesTotal) * 100)) : 100;
}

/** Écran « Contenu d'une archive » (maquette, écran 4). */
export default function ArchiveDetail({ path, onBack, onCheck, onMount }: Props) {
  const [overview, setOverview] = useState<ArchiveOverview | null>(null);
  const [entries, setEntries] = useState<EntryRow[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Dossier affiché : suite de noms depuis la racine de l'archive.
  const [folder, setFolder] = useState<string[]>([]);
  // État et dernier contrôle rangés dans la bibliothèque ; `null` : archive hors bibliothèque.
  const [item, setItem] = useState<LibraryItem | null>(null);
  // Extraction : `extracting` vrai du choix du dossier à la fin ; `progress` dès le premier événement.
  const [extracting, setExtracting] = useState(false);
  const [progress, setProgress] = useState<ExtractProgress | null>(null);
  const [stopping, setStopping] = useState(false);
  const [outcome, setOutcome] = useState<ExtractOutcome | null>(null);

  useEffect(() => {
    let alive = true;
    setFolder([]);
    setOutcome(null);
    Promise.all([archiveOverview(path), listEntries(path)])
      .then(([o, e]) => {
        if (!alive) return;
        setOverview(o);
        setEntries(e);
      })
      .catch((e) => alive && setError(errorMessage(e)));
    // Sans bibliothèque lisible, le détail reste utilisable : seul l'état manque.
    libraryList()
      .then((items) => alive && setItem(items.find((i) => i.path === path) ?? null))
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [path]);

  const tree = useMemo(() => buildTree(entries ?? []), [entries]);
  const rows = useMemo(() => {
    let nodes: TreeNode[] = tree;
    for (const part of folder) {
      nodes = nodes.find((n) => !n.entry && n.name === part)?.children ?? [];
    }
    return nodes;
  }, [tree, folder]);
  const name = path.split(/[\\/]/).pop() ?? path;
  const pill = item && item.status !== "unreadable" ? statusPill(item.status) : null;
  const lastCheck = lastCheckText(item ?? { last_check: null, stale: false });
  // « Extraire… » recopie le dossier affiché : toute l'archive depuis la racine.
  const extractTarget = folder.length > 0 ? folder[folder.length - 1] : name;

  async function extract() {
    const dest = await pickExtractFolder().catch((e) => {
      setOutcome({ kind: "error", message: errorMessage(e) });
      return null;
    });
    if (!dest) return;
    setExtracting(true);
    setStopping(false);
    setProgress(null);
    setOutcome(null);
    const onEvent = (e: ExtractEvent) => {
      if (e.event === "started") {
        setProgress({ filesDone: 0, filesTotal: e.files_total, bytesDone: 0, bytesTotal: e.bytes_total, current: "" });
      } else if (e.event === "progress") {
        setProgress({
          filesDone: e.files_done,
          filesTotal: e.files_total,
          bytesDone: e.bytes_done,
          bytesTotal: e.bytes_total,
          current: e.current,
        });
      }
    };
    try {
      const selection = folder.length > 0 ? [folder.join("/")] : [];
      const report = await archiveExtract(path, dest, selection, onEvent);
      setOutcome(report ? { kind: "done", report } : { kind: "stopped" });
    } catch (e) {
      setOutcome({ kind: "error", message: errorMessage(e) });
    } finally {
      setExtracting(false);
      setProgress(null);
    }
  }

  function stopExtract() {
    setStopping(true);
    archiveExtractCancel(path).catch(() => setStopping(false));
  }

  return (
    <section className="screen">
      <button type="button" className="back" onClick={onBack}>
        ← Mes archives
      </button>
      <header className="screen-header">
        <div className="titles">
          <div className="title-row">
            <h1>{name}</h1>
            {overview && pill && <span className={`pill ${pill.tone}`}>{pill.label}</span>}
          </div>
          <span className="lead">
            Ce que contient l'archive. Vous pouvez parcourir les dossiers sans rien extraire.
          </span>
        </div>
        <button type="button" onClick={() => onCheck(path)} disabled={error !== null}>
          Contrôler
        </button>
        <button
          type="button"
          onClick={extract}
          disabled={error !== null || entries === null || entries.length === 0 || extracting}
          title={`Recopier « ${extractTarget} » dans un dossier de votre choix`}
        >
          Extraire…
        </button>
        <button type="button" className="primary" onClick={() => onMount(path)} disabled={error !== null}>
          Ouvrir comme lecteur
        </button>
      </header>

      {error && (
        <p role="alert" className="banner">
          {error}
        </p>
      )}

      {extracting && (
        <section className="create-progress" aria-label="Extraction en cours">
          <div className="create-progress-head">
            <strong className="grow">Extraction de « {extractTarget} » en cours</strong>
            {progress && (
              <span className="muted">
                {progress.filesDone} fichier{progress.filesDone > 1 ? "s" : ""} sur {progress.filesTotal} ·{" "}
                {formatBytes(progress.bytesDone)} sur {formatBytes(progress.bytesTotal)}
              </span>
            )}
            <button type="button" disabled={stopping} onClick={stopExtract}>
              {stopping ? "Arrêt demandé…" : "Arrêter"}
            </button>
          </div>
          <span
            className="stage-bar"
            role="progressbar"
            aria-label="Extraction"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={progress ? percentOf(progress) : undefined}
            style={{ ["--fill" as string]: `${progress ? percentOf(progress) : 0}%` }}
          />
          {progress?.current && <span className="muted mono extract-current">{progress.current}</span>}
        </section>
      )}

      {outcome?.kind === "done" && outcome.report.ok && (
        <p role="status" className="notice ok">
          {outcome.report.message} Dossier : <span className="mono">{outcome.report.dest}</span>
        </p>
      )}
      {outcome?.kind === "done" && !outcome.report.ok && (
        <div role="alert" className="notice bad stacked">
          <span>{outcome.report.message}</span>
          <ul className="extract-failed">
            {outcome.report.failed.map((f) => (
              <li key={f.path}>
                <span className="mono">{f.path}</span> : {f.reason}
              </li>
            ))}
          </ul>
          <div>
            <button type="button" onClick={() => onCheck(path)}>
              Contrôler l'archive
            </button>
          </div>
        </div>
      )}
      {outcome?.kind === "stopped" && (
        <p role="status" className="notice">
          Extraction arrêtée : les fichiers déjà terminés sont complets, aucun fichier partiel n'a été laissé.
          Relancez « Extraire… » vers le même dossier pour finir.
        </p>
      )}
      {outcome?.kind === "error" && (
        <p role="alert" className="banner">
          {outcome.message}
        </p>
      )}

      {overview && (
        <div className="cards">
          <div className="card">
            <span className="label">Taille</span>
            <strong>
              {formatBytes(overview.archive_bytes)}{" "}
              <span className="muted">au lieu de {formatBytes(overview.logical_bytes)}</span>
            </strong>
          </div>
          <div className="card">
            <span className="label">Place gagnée</span>
            <strong className="good">{formatSaved(overview)}</strong>
          </div>
          <div className="card">
            <span className="label">Protection</span>
            <strong className="small">
              {overview.parity_bytes > 0 ? "Peut se réparer seule" : "Aucune réserve de secours"}
            </strong>
          </div>
          <div className="card">
            <span className="label">Dernier contrôle</span>
            <strong className="small">{lastCheck.charAt(0).toUpperCase() + lastCheck.slice(1)}</strong>
          </div>
        </div>
      )}

      <div role="tablist" aria-label="Sections de l'archive" className="tabs">
        <button type="button" role="tab" aria-selected="true">
          Contenu
        </button>
        {/* Maquette : l'onglet mène à l'écran 5 « Contrôler l'archive ». */}
        <button type="button" role="tab" aria-selected="false" onClick={() => onCheck(path)} disabled={error !== null}>
          État de santé
        </button>
      </div>

      <div role="tabpanel" aria-label="Contenu" className="screen">
        {entries === null && !error && <p className="muted">Lecture du contenu…</p>}
        {entries !== null && entries.length === 0 && <p className="muted">Cette archive est vide.</p>}
        {entries !== null && entries.length > 0 && (
          <>
            <nav aria-label="Dossier affiché" className="crumbs">
              <button type="button" onClick={() => setFolder([])} disabled={folder.length === 0}>
                {name}
              </button>
              {folder.map((part, i) => (
                <span key={i}>
                  {" › "}
                  <button
                    type="button"
                    onClick={() => setFolder(folder.slice(0, i + 1))}
                    disabled={i === folder.length - 1}
                  >
                    {part}
                  </button>
                </span>
              ))}
            </nav>
            <div className="table-wrap">
              <table className="grid">
                <thead>
                  <tr>
                    <th scope="col">Nom</th>
                    <th scope="col">Taille</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((n) => (
                    <tr key={n.path}>
                      <td>
                        {n.entry ? (
                          <span>
                            <span aria-hidden="true">📄 </span>
                            {n.name}
                          </span>
                        ) : (
                          <button
                            type="button"
                            className="name-link"
                            aria-label={`Dossier ${n.name}`}
                            onClick={() => setFolder([...folder, n.name])}
                          >
                            <span aria-hidden="true">📁 </span>
                            {n.name}
                          </button>
                        )}
                      </td>
                      <td>
                        {formatBytes(n.size)}
                        {!n.entry && (
                          <span className="muted">
                            {" "}
                            · {n.files} fichier{n.files > 1 ? "s" : ""}
                          </span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        )}
      </div>

      {overview && (
        <details className="tech">
          <summary>Détails techniques</summary>
          <span className="mono">
            Empreinte de l'archive : {overview.archive_root} · réserve {formatReserve(overview)} ·{" "}
            {overview.unique_chunks.toLocaleString("fr-FR")} morceaux uniques · format v
            {overview.format_version}
          </span>
        </details>
      )}
    </section>
  );
}
