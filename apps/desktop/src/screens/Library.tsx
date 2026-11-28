import { useCallback, useEffect, useMemo, useState } from "react";
import {
  errorMessage,
  libraryAdd,
  libraryList,
  libraryRemove,
  pickArchive,
  type LibraryItem,
} from "../lib/api";
import { formatBytes, formatRatio, shortRoot } from "../lib/format";

type SortKey = "name" | "archive" | "ratio";

interface Props {
  onOpen: (path: string) => void;
}

/** Écran Bibliothèque (cadrage §4.1) : archives connues, recherche, tri, actions rapides. */
export default function Library({ onOpen }: Props) {
  const [items, setItems] = useState<LibraryItem[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<SortKey>("name");
  const [typedPath, setTypedPath] = useState("");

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

  const openArchive = async () => {
    let path: string | null;
    try {
      path = await pickArchive();
    } catch (e) {
      setError(
        `sélecteur de fichiers indisponible (${errorMessage(e)}) : saisissez le chemin de l'archive ci-dessous.`,
      );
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
    const list = (items ?? []).filter(
      (i) => !q || i.name.toLocaleLowerCase("fr").includes(q) || i.path.toLocaleLowerCase("fr").includes(q),
    );
    const by: Record<SortKey, (a: LibraryItem, b: LibraryItem) => number> = {
      name: (a, b) => a.name.localeCompare(b.name, "fr"),
      archive: (a, b) => (b.overview?.archive_bytes ?? -1) - (a.overview?.archive_bytes ?? -1),
      ratio: (a, b) => (b.overview?.ratio ?? -1) - (a.overview?.ratio ?? -1),
    };
    return [...list].sort(by[sort]);
  }, [items, query, sort]);

  return (
    <section>
      <header className="screen-header">
        <h1>Bibliothèque</h1>
        <button type="button" className="primary" onClick={openArchive}>
          Ouvrir une archive…
        </button>
      </header>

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
          placeholder="…ou collez le chemin d'un fichier .vault"
          aria-label="Chemin d'une archive"
          value={typedPath}
          onChange={(e) => setTypedPath(e.target.value)}
        />
        <button type="submit" disabled={!typedPath.trim()}>
          Ajouter
        </button>
      </form>

      {error && (
        <p role="alert" className="error">
          {error}
        </p>
      )}

      {items === null && !error && <p className="empty">Chargement…</p>}

      {items !== null && items.length === 0 && (
        <div className="empty-state">
          <p>Aucune archive dans la bibliothèque.</p>
          <p className="empty">
            Ouvrez un fichier <code>.vault</code> pour voir son contenu sans l'extraire. La création
            d'archives arrive dans une prochaine version de l'app.
          </p>
        </div>
      )}

      {items !== null && items.length > 0 && (
        <>
          <div className="toolbar">
            <input
              type="search"
              placeholder="Rechercher une archive"
              aria-label="Rechercher une archive"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
            <label>
              Trier par{" "}
              <select value={sort} onChange={(e) => setSort(e.target.value as SortKey)}>
                <option value="name">nom</option>
                <option value="archive">taille d'archive</option>
                <option value="ratio">ratio</option>
              </select>
            </label>
          </div>
          <table className="grid">
            <thead>
              <tr>
                <th scope="col">Nom</th>
                <th scope="col">Statut</th>
                <th scope="col" className="num">
                  Archive
                </th>
                <th scope="col" className="num">
                  Taille logique
                </th>
                <th scope="col" className="num">
                  Ratio
                </th>
                <th scope="col">Racine</th>
                <th scope="col">
                  <span className="sr-only">Actions</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {visible.map((item) => (
                <tr key={item.path}>
                  <td title={item.path}>{item.name}</td>
                  <td>
                    {item.overview ? (
                      <span className="badge ok">Lisible</span>
                    ) : (
                      <span className="badge bad" title={item.error ?? undefined}>
                        Illisible
                      </span>
                    )}
                  </td>
                  <td className="num">{item.overview ? formatBytes(item.overview.archive_bytes) : "—"}</td>
                  <td className="num">{item.overview ? formatBytes(item.overview.logical_bytes) : "—"}</td>
                  <td className="num">{item.overview ? formatRatio(item.overview.ratio) : "—"}</td>
                  <td>
                    <code>{item.overview ? shortRoot(item.overview.archive_root) : "—"}</code>
                  </td>
                  <td className="actions">
                    <button type="button" disabled={!item.overview} onClick={() => onOpen(item.path)}>
                      Détail
                    </button>
                    <button type="button" onClick={() => remove(item.path)}>
                      Retirer
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {visible.length === 0 && <p className="empty">Aucune archive ne correspond à « {query} ».</p>}
          {visible.some((i) => i.error) && (
            <p className="empty">
              Une archive illisible a été déplacée, supprimée ou abîmée : survolez son statut pour le
              détail, ou retirez-la de la bibliothèque.
            </p>
          )}
        </>
      )}
    </section>
  );
}
