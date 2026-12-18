import { useEffect, useState } from "react";
import {
  appInfo,
  errorMessage,
  firstRunComplete,
  firstRunStatus,
  mountDriverStatus,
  settingsGet,
  updatesCheck,
  type AppInfo,
  type DriverStatus,
  type UpdateCheck,
} from "./lib/api";
import ArchiveDetail from "./screens/ArchiveDetail";
import Check from "./screens/Check";
import Library from "./screens/Library";
import Mount from "./screens/Mount";
import NewArchive from "./screens/NewArchive";
import Onboarding from "./screens/Onboarding";
import Repair from "./screens/Repair";
import Settings from "./screens/Settings";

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

export default function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [view, setView] = useState<View>({ name: "archives" });
  // Écran 2 : `null` tant que l'état de l'accueil n'est pas connu.
  const [welcome, setWelcome] = useState<boolean | null>(null);
  const [update, setUpdate] = useState<UpdateCheck | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);

  useEffect(() => {
    appInfo()
      .then(setInfo)
      .catch((e) => setError(errorMessage(e)));
    firstRunStatus()
      .then((s) => setWelcome(!s.completed))
      // Sans réponse, l'accueil n'est pas imposé : Mes archives reste accessible.
      .catch(() => setWelcome(false));
    // « Chercher les mises à jour au démarrage » (écran 8) : seulement si le réglage est coché.
    // Un échec ne gêne rien : il est montré, discrètement, dans Réglages.
    settingsGet()
      .then((s) => (s.check_updates_at_startup ? updatesCheck() : null))
      .then(setUpdate)
      .catch((e) => setUpdateError(errorMessage(e)));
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
  // Écran 8 : affiché dans la section « Ouverture comme lecteur » des réglages.
  const showDriver = view.name === "mount" || view.name === "archives";
  const needsDriver = welcome === true || showDriver || view.name === "settings" || view.name === "help";
  useEffect(() => {
    if (needsDriver) detectDriver();
  }, [needsDriver]);

  const section: Section =
    view.name === "detail" || view.name === "check" || view.name === "repair" || view.name === "mount"
      ? "archives"
      : view.name;
  const toArchives = () => setView({ name: "archives" });

  const finishWelcome = (then: "create" | "archives") => {
    // Un échec d'enregistrement ne bloque pas : l'accueil sera simplement proposé au prochain lancement.
    firstRunComplete().catch(() => undefined);
    setView({ name: then });
    setWelcome(false);
  };

  if (welcome === null) return null;
  if (welcome) {
    return (
      <Onboarding driver={driver} driverError={driverError} onCheckDriver={detectDriver} onFinish={finishWelcome} />
    );
  }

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
          <Settings
            version={info?.app_version ?? null}
            update={update}
            updateError={updateError}
            driver={driver}
            driverError={driverError}
            onCheckDriver={detectDriver}
            focusHelp={view.name === "help"}
          />
        )}
      </main>
    </div>
  );
}
