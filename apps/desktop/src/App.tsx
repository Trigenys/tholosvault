import { useEffect, useState } from "react";
import { appInfo, errorMessage, mountDriverStatus, type AppInfo, type DriverStatus } from "./lib/api";
import ArchiveDetail from "./screens/ArchiveDetail";
import Check from "./screens/Check";
import Library from "./screens/Library";
import Mount from "./screens/Mount";
import NewArchive from "./screens/NewArchive";
import Repair from "./screens/Repair";
import Upcoming from "./screens/Upcoming";

// Navigation et écrans : docs/produit/maquette-desktop.md.
type Section = "archives" | "create" | "settings" | "help";
type View =
  | { name: Section }
  | { name: "detail" | "check"; path: string }
  | { name: "repair"; path: string; from: "check" | "archives" }
  | { name: "mount"; path: string | null; from: "detail" | "archives" };

const NAV: { id: Section; label: string }[] = [
  { id: "archives", label: "Mes archives" },
  { id: "create", label: "Nouvelle archive" },
  { id: "settings", label: "Réglages" },
  { id: "help", label: "Aide et support" },
];

const UPCOMING: Record<Exclude<Section, "archives" | "create">, { title: string; text: string }> = {
  settings: {
    title: "Réglages",
    text: "Bientôt, vous pourrez régler ici le composant d'ouverture, les performances et la vie privée.",
  },
  help: {
    title: "Aide et support",
    text: "Bientôt, vous trouverez ici l'aide, l'historique des opérations et le fichier de diagnostic.",
  },
};

export default function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [view, setView] = useState<View>({ name: "archives" });

  useEffect(() => {
    appInfo()
      .then(setInfo)
      .catch((e) => setError(errorMessage(e)));
  }, []);

  const [driver, setDriver] = useState<DriverStatus | null>(null);
  const [driverError, setDriverError] = useState<string | null>(null);

  const detectDriver = () => {
    setDriverError(null);
    mountDriverStatus()
      .then(setDriver)
      .catch((e) => setDriverError(errorMessage(e)));
  };

  // Détection du composant d'ouverture à l'arrivée sur les écrans 1 et 7 (sans effet de bord).
  const showDriver = view.name === "mount" || view.name === "archives";
  useEffect(() => {
    if (showDriver) detectDriver();
  }, [showDriver]);

  const section: Section =
    view.name === "detail" || view.name === "check" || view.name === "repair" || view.name === "mount"
      ? "archives"
      : view.name;
  const toArchives = () => setView({ name: "archives" });

  return (
    <div className="shell">
      <nav className="sidebar" aria-label="Navigation principale">
        <div className="brand">
          <svg aria-hidden="true" width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinejoin="round">
            <path d="M12 2 3 7v10l9 5 9-5V7z" />
            <path d="M3 7l9 5 9-5M12 12v10" />
          </svg>
          <span>tholosvault</span>
        </div>
        {NAV.map((item) => (
          <a
            key={item.id}
            href={`#${item.id}`}
            aria-current={section === item.id ? "page" : undefined}
            onClick={(e) => {
              e.preventDefault();
              setView({ name: item.id });
            }}
          >
            {item.label}
          </a>
        ))}
        <div className="grow" />
        {showDriver && (driver || driverError) && (
          <div className="driver-line" role="status" aria-label="Composant d'ouverture">
            <span className={`dot ${driver?.state === "ready" ? "ok" : "bad"}`} aria-hidden="true" />
            {driver?.state === "ready"
              ? "Ouverture comme lecteur : prête"
              : driver?.state === "missing"
                ? "Ouverture comme lecteur : composant à installer"
                : "Ouverture comme lecteur : indisponible"}
          </div>
        )}
        <p className="version">
          {error ? (
            <span className="error">L'application n'arrive pas à lire les archives : {error}</span>
          ) : info ? (
            <>Version {info.app_version}</>
          ) : (
            <>Chargement…</>
          )}
        </p>
      </nav>
      <main className="content">
        {view.name === "archives" && (
          <Library
            onOpen={(path) => setView({ name: "detail", path })}
            onMount={(path) => setView({ name: "mount", path, from: "archives" })}
            onCreate={() => setView({ name: "create" })}
            onRepair={(path) => setView({ name: "repair", path, from: "archives" })}
          />
        )}
        {view.name === "detail" && (
          <ArchiveDetail
            path={view.path}
            onBack={toArchives}
            onCheck={(path) => setView({ name: "check", path })}
            onMount={(path) => setView({ name: "mount", path, from: "detail" })}
          />
        )}
        {view.name === "check" && (
          <Check
            path={view.path}
            onBack={() => setView({ name: "detail", path: view.path })}
            onRepair={() => setView({ name: "repair", path: view.path, from: "check" })}
          />
        )}
        {view.name === "repair" && (
          <Repair
            path={view.path}
            onBack={() => (view.from === "archives" ? toArchives() : setView({ name: "check", path: view.path }))}
            backLabel={view.from === "archives" ? "Mes archives" : undefined}
            onCheckAgain={() => setView({ name: "check", path: view.path })}
            onLibrary={toArchives}
          />
        )}
        {view.name === "create" && <NewArchive onOpen={(path) => setView({ name: "detail", path })} />}
        {view.name === "mount" && (
          <Mount
            path={view.path}
            driver={driver}
            onRetryDriver={detectDriver}
            onBack={() =>
              view.from === "detail" && view.path ? setView({ name: "detail", path: view.path }) : toArchives()
            }
          />
        )}
        {(view.name === "settings" || view.name === "help") && (
          <Upcoming {...UPCOMING[view.name]} />
        )}
      </main>
    </div>
  );
}
