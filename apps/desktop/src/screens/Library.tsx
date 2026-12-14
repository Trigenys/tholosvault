import { useCallback, useEffect, useMemo, useState } from "react";
import {
  errorMessage,
  libraryAdd,
  libraryList,
  libraryRemove,
  pickArchive,
  type LibraryItem,
} from "../lib/api";
import { formatBytes, formatSaved } from "../lib/format";

interface Props {
  onOpen: (path: string) => void;
  onCreate: () => void;
  /** « Ouvrir » : écran « Ouvrir comme un lecteur » pour cette archive. */
  onMount: (path: string) => void;
}


/** Écran « Mes archives » (maquette, écran 1). */
export default function Library({ onOpen, onCreate, onMount }: Props) {
  const [items, setItems] = useState<LibraryItem[] | null>(null);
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
  }, []);

  useEffect(reload, [reload]);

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
                {visible.map((item) => (
                  <tr key={item.path} className={item.overview ? undefined : "row-bad"}>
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
                      {item.overview ? (
                        <span className="pill ok">Prête</span>
                      ) : (
                        <span className="pill bad" title={item.error ?? undefined}>
                          Ne s'ouvre plus
                        </span>
                      )}
                    </td>
                    <td>
                      {item.overview ? (
                        <>
                          {formatBytes(item.overview.archive_bytes)}{" "}
                          <span className="muted">au lieu de {formatBytes(item.overview.logical_bytes)}</span>
                        </>
                      ) : (
                        "—"
                      )}
                    </td>
                    <td>{item.overview ? formatSaved(item.overview) : "—"}</td>
                    <td className="muted">{item.overview ? "pas encore contrôlée" : "—"}</td>
                    <td className="actions">
                      {item.overview ? (
                        <button type="button" onClick={() => onMount(item.path)}>
                          Ouvrir
                        </button>
                      ) : (
                        <button type="button" onClick={() => remove(item.path)}>
                          Retirer de la liste
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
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
