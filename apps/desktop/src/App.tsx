import { useEffect, useState } from "react";
import { appInfo, errorMessage, type AppInfo } from "./lib/api";
import ArchiveDetail from "./screens/ArchiveDetail";
import Library from "./screens/Library";

type View = { name: "library" } | { name: "detail"; path: string };

export default function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [view, setView] = useState<View>({ name: "library" });

  useEffect(() => {
    appInfo()
      .then(setInfo)
      .catch((e) => setError(errorMessage(e)));
  }, []);

  const toLibrary = () => setView({ name: "library" });

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand">tholosvault</div>
        <nav aria-label="Navigation principale">
          <ul>
            <li>
              <a
                href="#bibliotheque"
                aria-current={view.name === "library" ? "page" : undefined}
                onClick={(e) => {
                  e.preventDefault();
                  toLibrary();
                }}
              >
                Bibliothèque
              </a>
            </li>
          </ul>
        </nav>
      </aside>
      <main className="content">
        {view.name === "library" ? (
          <Library onOpen={(path) => setView({ name: "detail", path })} />
        ) : (
          <ArchiveDetail path={view.path} onBack={toLibrary} />
        )}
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
