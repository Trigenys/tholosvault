import { useCallback, useEffect, useMemo, useState } from "react";
import {
  archiveUnmount,
  errorMessage,
  libraryAdd,
  libraryList,
  libraryRemove,
  mountsList,
  pickArchive,
  type LibraryItem,
  type MountInfo,
} from "../lib/api";
import { formatAgo, formatBytes, formatSaved } from "../lib/format";

interface Props {
  onOpen: (path: string) => void;
  onCreate: () => void;
  /** « Ouvrir » : écran « Ouvrir comme un lecteur » pour cette archive. */
  onMount: (path: string) => void;
  /** « Réparer » : écran 6 pour cette archive. */
  onRepair: (path: string) => void;
}

/** « 3 fichiers abîmés », « 1 partie abîmée » (réserve seule touchée). */
function damagePhrase(files: number, chunks: number): string {
  if (files > 0) return `${files} fichier${files > 1 ? "s" : ""} abîmé${files > 1 ? "s" : ""}`;
  return `${chunks} partie${chunks > 1 ? "s" : ""} abîmée${chunks > 1 ? "s" : ""}`;
}

/** Colonne « Dernier contrôle » : quand, et ce qu'il a trouvé. */
function lastCheckText(item: LibraryItem): string {
  const c = item.last_check;
  if (!c) return "pas encore contrôlée";
  const when = formatAgo(c.at);
  if (item.stale) return `${when} · modifiée depuis, à contrôler`;
  if (c.healthy) return `${when} · tout va bien`;
  return `${when} · ${damagePhrase(c.affected_files, c.damaged_chunks)}`;
}

/** Pastille « État » : ouverte comme lecteur d'abord, sinon l'état rangé par le cœur. */
function StatusPill({ item, mount }: { item: LibraryItem; mount: MountInfo | undefined }) {
  if (mount) {
    // Lettre de lecteur (Windows) affichée telle quelle ; un dossier (Linux, macOS) en infobulle.
    const letter = /^[A-Za-z]:\\?$/.test(mount.mountpoint);
    return letter ? (
      <span className="pill info">Ouverte sur {mount.mountpoint.replace(/\\$/, "")}</span>
    ) : (
      <span className="pill info" title={mount.mountpoint}>
        Ouverte comme lecteur
      </span>
    );
  }
  switch (item.status) {
    case "healthy":
      return <span className="pill ok">En bon état</span>;
    case "needs_repair":
      return <span className="pill bad">À réparer</span>;
    case "unreadable":
      return (
        <span className="pill bad" title={item.error ?? undefined}>
          Ne s'ouvre plus
        </span>
      );
    default:
      return <span className="pill neutral">À contrôler</span>;
  }
}

/** Écran « Mes archives » (maquette, écran 1). */
export default function Library({ onOpen, onCreate, onMount, onRepair }: Props) {
  const [items, setItems] = useState<LibraryItem[] | null>(null);
  const [mounts, setMounts] = useState<MountInfo[]>([]);
  const [closing, setClosing] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [typedPath, setTypedPath] = useState("");
  const [askPath, setAskPath] = useState(false);

  const reload = useCallback(() => {
    libraryList()
      .then((list) => {
        setItems(list);
        setError(null);
      })
      .catch((e) => setError(errorMessage(e)));
    // Sans la liste des lecteurs, le tableau reste utile : on n'affiche simplement pas « Ouverte sur ».
    mountsList()
      .then(setMounts)
      .catch(() => setMounts([]));
  }, []);

  useEffect(reload, [reload]);

  const close = async (path: string) => {
    setClosing(path);
    try {
      await archiveUnmount(path);
      setError(null);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setClosing(null);
      reload();
    }
  };

  const add = async (path: string) => {
    try {
      const item = await libraryAdd(path);
      onOpen(item.path);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const addExisting = async () => {
    let path: string | null;
    try {
      path = await pickArchive();
    } catch {
      // Sans sélecteur système (environnement sans bureau), on propose de coller le chemin.
      setAskPath(true);
      return;
    }
    if (path) await add(path);
  };

  const remove = async (path: string) => {
    try {
      await libraryRemove(path);
      reload();
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const visible = useMemo(() => {
    const q = query.trim().toLocaleLowerCase("fr");
    return (items ?? [])
      .filter((i) => !q || i.name.toLocaleLowerCase("fr").includes(q) || i.path.toLocaleLowerCase("fr").includes(q))
      .sort((a, b) => a.name.localeCompare(b.name, "fr"));
  }, [items, query]);

  const mountOf = (path: string) => mounts.find((m) => m.path === path);
  const toRepair = (items ?? []).filter((i) => i.status === "needs_repair");
  const readable = (items ?? []).filter((i) => i.overview);
  const saved = readable.reduce(
    (s, i) => s + Math.max(0, i.overview!.logical_bytes - i.overview!.archive_bytes),
    0,
  );

  return (
    <section className="screen">
      <header className="screen-header">
        <div className="titles">
          <h1>Mes archives</h1>
          <span className="lead">
            Une archive, c'est un dossier compressé dans un seul fichier. Il prend moins de place et
            s'ouvre comme une clé USB.
          </span>
        </div>
        <button type="button" onClick={addExisting}>
          Ajouter une archive existante
        </button>
        <button type="button" className="primary" onClick={onCreate}>
          Nouvelle archive
        </button>
      </header>

      {askPath && (
        <form
          className="toolbar"
          onSubmit={(e) => {
            e.preventDefault();
            if (typedPath.trim()) void add(typedPath.trim());
          }}
        >
          <input
            type="text"
            className="grow"
            placeholder="Collez le chemin d'une archive (fichier .vault)"
            aria-label="Chemin d'une archive"
            value={typedPath}
            onChange={(e) => setTypedPath(e.target.value)}
          />
          <button type="submit" disabled={!typedPath.trim()}>
            Ajouter
          </button>
        </form>
      )}

      {error && (
        <p role="alert" className="banner">
          {error}
        </p>
      )}

      {toRepair.map((item) => (
        <div key={item.path} role="alert" className="notice bad">
          <span className="dot bad" aria-hidden="true" />
          <span className="grow">
            <strong>{item.name}</strong>{" "}
            {item.last_check?.repairable === false
              ? "est endommagée au-delà de sa réserve de secours. Réparez ce qui peut l'être, puis gardez une autre copie à portée."
              : "est légèrement endommagée. Pas d'inquiétude : elle contient de quoi se réparer elle-même."}
          </span>
          <button type="button" className="danger" onClick={() => onRepair(item.path)}>
            Réparer
          </button>
        </div>
      ))}

      {items === null && !error && <p className="muted">Chargement…</p>}

      {items !== null && items.length === 0 && (
        <div className="empty-state">
          <p>Vous n'avez encore aucune archive.</p>
          <p className="muted">
            Ajoutez une archive existante pour parcourir son contenu sans rien extraire.
          </p>
        </div>
      )}

      {items !== null && items.length > 0 && (
        <>
          <input
            type="search"
            className="search"
            placeholder="Rechercher une archive"
            aria-label="Rechercher une archive"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <div className="table-wrap">
            <table className="grid">
              <thead>
                <tr>
                  <th scope="col">Nom</th>
                  <th scope="col">État</th>
                  <th scope="col">Taille</th>
                  <th scope="col">Place gagnée</th>
                  <th scope="col">Dernier contrôle</th>
                  <th scope="col">
                    <span className="sr-only">Actions</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {visible.map((item) => {
                  const mount = mountOf(item.path);
                  const bad = item.status === "needs_repair" || item.status === "unreadable";
                  return (
                    <tr key={item.path} className={bad ? "row-bad" : undefined}>
                      <td title={item.path}>
                        {item.overview ? (
                          <button type="button" className="name-link" onClick={() => onOpen(item.path)}>
                            {item.name}
                          </button>
                        ) : (
                          <span className="name">{item.name}</span>
                        )}
                      </td>
                      <td>
                        <StatusPill item={item} mount={mount} />
                      </td>
                      <td className="wrap">
                        {item.overview ? (
                          <>
                            {formatBytes(item.overview.archive_bytes)}{" "}
                            <span className="muted nobreak">au lieu de {formatBytes(item.overview.logical_bytes)}</span>
                          </>
                        ) : (
                          "—"
                        )}
                      </td>
                      <td>{item.overview ? formatSaved(item.overview) : "—"}</td>
                      <td className={`wrap ${item.status === "needs_repair" ? "bad-text" : "soft"}`}>
                        {item.overview ? lastCheckText(item) : "—"}
                      </td>
                      <td className="actions">
                        {!item.overview ? (
                          <button type="button" onClick={() => remove(item.path)}>
                            Retirer de la liste
                          </button>
                        ) : mount ? (
                          <button
                            type="button"
                            disabled={closing === item.path}
                            onClick={() => close(item.path)}
                          >
                            {closing === item.path ? "Fermeture…" : "Fermer"}
                          </button>
                        ) : item.status === "needs_repair" ? (
                          <button type="button" className="danger" onClick={() => onRepair(item.path)}>
                            Réparer
                          </button>
                        ) : (
                          <button type="button" onClick={() => onMount(item.path)}>
                            Ouvrir
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          {visible.length === 0 && <p className="muted">Aucune archive ne correspond à « {query} ».</p>}
          {visible.some((i) => i.error) && (
            <p className="muted">
              Une archive qui ne s'ouvre plus a sans doute été déplacée ou supprimée. Survolez son état
              pour en savoir plus, puis retirez-la de la liste ou ajoutez-la à nouveau depuis son
              nouvel emplacement.
            </p>
          )}
          <p className="summary">
            {items.length} archive{items.length > 1 ? "s" : ""} · {formatBytes(saved)} de place gagnée
            sur votre disque.
          </p>
        </>
      )}
    </section>
  );
}
