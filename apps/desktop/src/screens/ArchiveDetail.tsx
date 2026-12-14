import { useEffect, useMemo, useState } from "react";
import {
  archiveOverview,
  errorMessage,
  listEntries,
  type ArchiveOverview,
  type EntryRow,
} from "../lib/api";
import { formatBytes, formatReserve, formatSaved } from "../lib/format";
import { buildTree, type TreeNode } from "../lib/tree";

interface Props {
  path: string;
  onBack: () => void;
  /** Ouvre l'écran « Contrôler l'archive ». */
  onCheck: (path: string) => void;
  /** Ouvre l'écran « Ouvrir comme un lecteur ». */
  onMount: (path: string) => void;
}

const SOON = "Arrive dans une prochaine version de l'application.";

/** Écran « Contenu d'une archive » (maquette, écran 4). */
export default function ArchiveDetail({ path, onBack, onCheck, onMount }: Props) {
  const [overview, setOverview] = useState<ArchiveOverview | null>(null);
  const [entries, setEntries] = useState<EntryRow[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Dossier affiché : suite de noms depuis la racine de l'archive.
  const [folder, setFolder] = useState<string[]>([]);

  useEffect(() => {
    let alive = true;
    setFolder([]);
    Promise.all([archiveOverview(path), listEntries(path)])
      .then(([o, e]) => {
        if (!alive) return;
        setOverview(o);
        setEntries(e);
      })
      .catch((e) => alive && setError(errorMessage(e)));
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

  return (
    <section className="screen">
      <button type="button" className="back" onClick={onBack}>
        ← Mes archives
      </button>
      <header className="screen-header">
        <div className="titles">
          <div className="title-row">
            <h1>{name}</h1>
            {overview && <span className="pill ok">Prête</span>}
          </div>
          <span className="lead">
            Ce que contient l'archive. Vous pouvez parcourir les dossiers sans rien extraire.
          </span>
        </div>
        <button type="button" onClick={() => onCheck(path)} disabled={error !== null}>
          Contrôler
        </button>
        <button type="button" disabled title={SOON}>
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
            <strong className="small">Pas encore contrôlée</strong>
          </div>
        </div>
      )}

      <div role="tablist" aria-label="Sections de l'archive" className="tabs">
        <button type="button" role="tab" aria-selected="true">
          Contenu
        </button>
        <button type="button" role="tab" aria-selected="false" disabled title={SOON}>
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
