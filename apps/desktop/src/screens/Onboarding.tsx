import { useState } from "react";
import { driverOpenInstallPage, errorMessage, type DriverStatus } from "../lib/api";

interface Props {
  driver: DriverStatus | null;
  driverError: string | null;
  onCheckDriver: () => void;
  /** Fin de l'accueil ; `then` : écran à ouvrir ensuite. */
  onFinish: (then: "create" | "archives") => void;
}

const STEPS = ["Bienvenue", "Composant d’ouverture", "C’est prêt"];

const OS_LABEL: Record<string, string> = { windows: "Windows", macos: "macOS", linux: "Linux" };

function BrandMark() {
  return (
    <svg aria-hidden="true" width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinejoin="round">
      <path d="M12 2 3 7v10l9 5 9-5V7z" />
      <path d="M3 7l9 5 9-5M12 12v10" />
    </svg>
  );
}

/** Écran « Premier lancement » (maquette, écran 2) : accueil, composant d'ouverture, première archive. */
export default function Onboarding({ driver, driverError, onCheckDriver, onFinish }: Props) {
  const [step, setStep] = useState(0);
  const [installError, setInstallError] = useState<string | null>(null);
  const [installStarted, setInstallStarted] = useState(false);

  const os = driver?.os ?? "";
  const windows = os === "windows";
  const component = driver?.driver ?? (windows ? "WinFsp" : "Composant d’ouverture");
  const canInstall = driver?.state === "missing" && driver.install_url !== null;

  const install = async () => {
    setInstallError(null);
    try {
      await driverOpenInstallPage();
      setInstallStarted(true);
    } catch (e) {
      setInstallError(errorMessage(e));
    }
  };

  return (
    <div className="welcome">
      <main className="welcome-main">
        <div className="welcome-head">
          <BrandMark />
          <span className="welcome-brand">tholosvault</span>
          <span className="welcome-count">
            Étape {step + 1} sur {STEPS.length}
          </span>
        </div>

        <ol className="welcome-steps" aria-label="Étapes">
          {STEPS.map((label, i) => (
            <li key={label} aria-current={i === step ? "step" : undefined} className={i < step ? "done" : undefined}>
              <span className={`welcome-bar ${i <= step ? "on" : ""}`} aria-hidden="true" />
              <span>{label}</span>
            </li>
          ))}
        </ol>

        {step === 0 && (
          <section className="welcome-card" aria-label="Bienvenue">
            <h1>Bienvenue dans tholosvault</h1>
            <p className="soft">
              Une archive, c’est un dossier compressé dans un seul fichier. Il prend moins de place et s’ouvre comme
              une clé USB.
            </p>
            <p className="soft">
              Chaque archive garde une réserve de secours : si une partie s’abîme, l’app la contrôle et la répare
              pour vous.
            </p>
          </section>
        )}

        {step === 1 && (
          <section className="welcome-card" aria-label="Composant d’ouverture">
            <h1>Une dernière chose : le composant d’ouverture</h1>
            {driver?.state === "unsupported" ? (
              <p className="soft">{driver.message}</p>
            ) : (
              <p className="soft">
                Pour ouvrir une archive comme une clé USB, {OS_LABEL[os] ?? "votre ordinateur"} a besoin d’un petit
                composant gratuit{driver?.driver ? `, ${driver.driver}` : ""}. Sans lui, vous pouvez quand même créer,
                contrôler et réparer vos archives.
              </p>
            )}

            <div className="welcome-driver" role="status" aria-label="État du composant d’ouverture">
              <div className="welcome-fact">
                <span className="label">Votre ordinateur</span>
                <strong>{OS_LABEL[os] ?? (driver ? os : "Détection…")}</strong>
              </div>
              <div className="welcome-fact">
                <span className="label">{component}</span>
                <strong className="welcome-state">
                  <span
                    className={`dot ${driver?.state === "ready" ? "ok" : driver?.state === "missing" ? "warn" : ""}`}
                    aria-hidden="true"
                  />
                  {driverError
                    ? "Détection impossible"
                    : !driver
                      ? "Détection…"
                      : driver.state === "ready"
                        ? "Installé"
                        : driver.state === "missing"
                          ? "Pas encore installé"
                          : "Pas disponible sur cet ordinateur"}
                </strong>
              </div>
              {canInstall && (
                <button type="button" className="primary" onClick={install}>
                  Installer (1 minute)
                </button>
              )}
            </div>

            {windows && <p className="muted small">Sur Mac ou Linux, l’app propose automatiquement l’équivalent.</p>}
            {driver?.state === "missing" && !canInstall && driver.install_hint && (
              <p className="soft small">{driver.install_hint}</p>
            )}
            {installStarted && (
              <p className="soft small">
                La page d’installation s’est ouverte dans votre navigateur. Une fois l’installation terminée :
              </p>
            )}
            {(installStarted || (driver?.state === "missing" && !canInstall) || driverError) && (
              <div>
                <button type="button" onClick={onCheckDriver}>
                  Relancer la détection
                </button>
              </div>
            )}
            {(installError || driverError) && (
              <p role="alert" className="banner">
                {installError ?? driverError}
              </p>
            )}

            <div className="help-box">
              <strong>Bon à savoir pour les joueurs</strong>
              <span>
                Certains jeux en ligne protégés contre la triche refusent de se lancer depuis une archive ouverte comme
                lecteur. Pour ces jeux-là, utilisez plutôt « Extraire » : les fichiers sont recopiés normalement sur le
                disque.
              </span>
            </div>
          </section>
        )}

        {step === 2 && (
          <section className="welcome-card" aria-label="C’est prêt">
            <h1>C’est prêt</h1>
            <p className="soft">
              Commencez par créer votre première archive à partir d’un dossier, ou retrouvez une archive que vous
              avez déjà dans Mes archives.
            </p>
            {driver && driver.state !== "ready" && (
              <p className="muted small">
                Le composant d’ouverture pourra être installé plus tard, depuis Réglages.
              </p>
            )}
          </section>
        )}

        <div className="welcome-actions">
          {step > 0 ? (
            <button type="button" onClick={() => setStep(step - 1)}>
              Retour
            </button>
          ) : (
            <span />
          )}
          <div className="welcome-actions-end">
            {step === 1 && driver?.state !== "ready" && (
              <button type="button" className="quiet" onClick={() => setStep(2)}>
                Plus tard
              </button>
            )}
            {step < 2 ? (
              <button type="button" className="primary" onClick={() => setStep(step + 1)}>
                Continuer
              </button>
            ) : (
              <>
                <button type="button" onClick={() => onFinish("archives")}>
                  Aller à Mes archives
                </button>
                <button type="button" className="primary" onClick={() => onFinish("create")}>
                  Créer ma première archive
                </button>
              </>
            )}
          </div>
        </div>
      </main>
    </div>
  );
}
