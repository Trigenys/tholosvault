import { useEffect, useMemo, useState } from "react";
import {
  archiveOverview,
  errorMessage,
  listEntries,
  type ArchiveOverview,
  type EntryRow,
} from "../lib/api";
import { formatBytes, formatRatio } from "../lib/format";
import { buildTree, type TreeNode } from "../lib/tree";

interface Props {
  path: string;
  onBack: () => void;
}

/** Détail d'une archive (cadrage §4.1) : en-tête et onglet Contenu. */
export default function ArchiveDetail({ path, onBack }: Props) {
  const [overview, setOverview] = useState<ArchiveOverview | null>(null);
  const [entries, setEntries] = useState<EntryRow[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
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
  const name = path.split(/[\\/]/).pop() ?? path;

  return (
    <section>
      <button type="button" className="link" onClick={onBack}>
        ← Bibliothèque
      </button>
      <header className="screen-header">
        <h1>{name}</h1>
      </header>
      <p className="path" title={path}>
        {path}
      </p>

      {error && (
        <p role="alert" className="error">
          {error}
        </p>
      )}

      {overview && (
        <dl className="facts">
          <div>
            <dt>Fichiers</dt>
            <dd>{overview.files.toLocaleString("fr-FR")}</dd>
          </div>
          <div>
            <dt>Taille logique</dt>
            <dd>{formatBytes(overview.logical_bytes)}</dd>
          </div>
          <div>
            <dt>Archive</dt>
            <dd>
              {formatBytes(overview.archive_bytes)} (ratio {formatRatio(overview.ratio)})
            </dd>
          </div>
          <div>
            <dt>Parité</dt>
            <dd>
              {overview.parity_bytes === 0
                ? "aucune"
                : `${overview.parity_percent.toLocaleString("fr-FR", { maximumFractionDigits: 1 })} %`}
            </dd>
          </div>
          <div className="wide">
            <dt>Racine</dt>
            <dd>
              <code>{overview.archive_root}</code>
            </dd>
          </div>
        </dl>
      )}

      <div role="tablist" aria-label="Onglets de l'archive" className="tabs">
        <button type="button" role="tab" aria-selected="true">
          Contenu
        </button>
        <button type="button" role="tab" aria-selected="false" disabled title="Prochaine version de l'app">
          Intégrité
        </button>
      </div>

      <div role="tabpanel" aria-label="Contenu">
        {entries === null && !error && <p className="empty">Lecture de la table des fichiers…</p>}
        {entries !== null && entries.length === 0 && <p className="empty">Archive vide.</p>}
        {entries !== null && entries.length > 0 && (
          <ul role="tree" aria-label="Arborescence de l'archive" className="tree">
            {tree.map((n) => (
              <Node key={n.path} node={n} depth={1} />
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}

function Node({ node, depth }: { node: TreeNode; depth: number }) {
  const [open, setOpen] = useState(depth === 1);
  if (node.entry) {
    return (
      <li role="treeitem" aria-level={depth} className="file">
        <span className="name">{node.name}</span>
        <span className="meta">
          {formatBytes(node.size)} · {node.entry.chunks} morceau{node.entry.chunks > 1 ? "x" : ""}
        </span>
      </li>
    );
  }
  return (
    <li role="treeitem" aria-level={depth} aria-expanded={open} className="dir">
      <button type="button" className="toggle" onClick={() => setOpen(!open)}>
        <span aria-hidden="true">{open ? "▾" : "▸"}</span> {node.name}/
      </button>
      <span className="meta">
        {node.files} fichier{node.files > 1 ? "s" : ""} · {formatBytes(node.size)}
      </span>
      {open && (
        <ul role="group">
          {node.children.map((c) => (
            <Node key={c.path} node={c} depth={depth + 1} />
          ))}
        </ul>
      )}
    </li>
  );
}
