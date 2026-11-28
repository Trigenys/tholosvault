import { useEffect, useState } from "react";
import { appInfo, errorMessage, type AppInfo } from "./lib/api";

export default function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    appInfo()
      .then(setInfo)
      .catch((e) => setError(errorMessage(e)));
  }, []);

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand">tholosvault</div>
        <nav aria-label="Navigation principale">
          <ul>
            <li>
              <a href="#bibliotheque" aria-current="page">
                Bibliothèque
              </a>
            </li>
          </ul>
        </nav>
      </aside>
      <main className="content">
        <h1>Bibliothèque</h1>
        <p className="empty">
          Aucune archive pour l'instant. L'ouverture et la création d'archives arrivent dans les
          prochaines versions de l'app.
        </p>
      </main>
      <footer className="status" role="contentinfo">
        {error ? (
          <span className="error">Cœur indisponible : {error}</span>
        ) : info ? (
          <span>
            App {info.app_version} · format v{info.format_version} (lit v
            {info.min_format_version} à v{info.format_version})
          </span>
        ) : (
          <span>Chargement…</span>
        )}
      </footer>
    </div>
  );
}
