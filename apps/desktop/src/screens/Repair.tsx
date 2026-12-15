import { useRef, useState } from "react";
import { archiveRepair, errorMessage, type RepairOutcome } from "../lib/api";
import { formatDuration } from "../lib/format";

interface Props {
  path: string;
  /** Retour à l'écran d'origine (« Contrôler l'archive » par défaut). */
  onBack: () => void;
  /** Libellé du retour ; par défaut « Contrôle de <archive> ». */
  backLabel?: string;
  /** « Contrôler à nouveau » : nouveau contrôle de l'archive. */
  onCheckAgain: () => void;
  /** « Retour à mes archives ». */
  onLibrary: () => void;
}

type Phase = "ready" | "running" | "done" | "failed";

const OTHER_COPY_SOON = "Réparer avec une autre copie arrive dans une prochaine version de l'application.";

const fileName = (f: string) => f.split("/").pop() ?? f;

/** Écran « Réparer » (maquette, écran 6) : réserve de secours locale, copie de sécurité préalable. */
export default function Repair({ path, onBack, backLabel, onCheckAgain, onLibrary }: Props) {
  const name = path.split(/[\\/]/).pop() ?? path;
  const [phase, setPhase] = useState<Phase>("ready");
  const [outcome, setOutcome] = useState<RepairOutcome | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [elapsed, setElapsed] = useState(0);
  const busy = useRef(false);

  const repair = () => {
    if (busy.current) return;
    busy.current = true;
    setPhase("running");
    setError(null);
    const start = performance.now();
    archiveRepair({ path, backup: true })
      .then((o) => {
        setElapsed(performance.now() - start);
        setOutcome(o);
        setPhase("done");
      })
      .catch((e) => {
        setError(errorMessage(e));
        setPhase("failed");
      })
      .finally(() => {
        busy.current = false;
      });
  };

  // Une réparation a écrit quelque chose (même partielle) : la copie de sécurité existe.
  const wrote = outcome !== null && (outcome.status === "repaired" || outcome.patched_shards > 0);
  const lost = outcome?.unrecoverable_files ?? [];
  const rows = outcome
    ? [
        ...outcome.repaired_files.map((f) => ({ file: f, ok: true })),
        ...outcome.unrecoverable_files.map((f) => ({ file: f, ok: false })),
      ]
    : [];

  return (
    <section className="screen">
      <button type="button" className="back" onClick={onBack}>
        ← {backLabel ?? `Contrôle de ${name}`}
      </button>
      <header className="screen-header">
        <div className="titles">
          <h1>Réparer {name}</h1>
          <span className="lead">
            Les parties abîmées sont reconstruites à partir de la réserve de secours rangée dans l'archive.
          </span>
        </div>
        <div className="field-inline">
          <label htmlFor="repair-source">Réparer avec</label>
          <select id="repair-source" defaultValue="reserve" disabled={phase === "running"}>
            <option value="reserve">la réserve de secours</option>
            <option value="other" disabled title={OTHER_COPY_SOON}>
              une autre copie de l'archive…
            </option>
          </select>
        </div>
      </header>

      {(phase === "ready" || phase === "failed") && (
        <div className="notice">
          <span className="grow">
            Une copie de sécurité de l'archive est faite avant, au cas où. La réparation ne peut pas être
            interrompue.
          </span>
          <button type="button" className="primary" onClick={repair}>
            {phase === "failed" ? "Réessayer" : "Réparer maintenant"}
          </button>
        </div>
      )}

      {phase === "failed" && (
        <p role="alert" className="banner">
          {error}
        </p>
      )}

      {phase === "running" && (
        <div role="status" className="notice">
          <span className="dot" aria-hidden="true" />
          <span className="grow">Réparation en cours… Gardez l'application ouverte jusqu'à la fin.</span>
        </div>
      )}

      {phase === "done" && outcome && (wrote || outcome.status === "nothing_to_do") && (
        <div role="status" className="notice ok">
          <span className="dot ok" aria-hidden="true" />
          <span className="grow">
            {outcome.status === "nothing_to_do" ? (
              outcome.message
            ) : (
              <>
                <strong>Réparation terminée en {formatDuration(elapsed)}.</strong>{" "}
                {outcome.backup_path && (
                  <span className="soft">Une copie de sécurité a été faite avant, au cas où.</span>
                )}
              </>
            )}
          </span>
        </div>
      )}

      {phase === "done" && outcome && !wrote && outcome.status === "unrepairable" && (
        <div role="alert" className="notice bad">
          <span className="dot bad" aria-hidden="true" />
          <span className="grow">{outcome.message}</span>
        </div>
      )}

      {phase === "done" && outcome && outcome.status !== "nothing_to_do" && (
        <div className="cards two">
          <div className="card">
            <span className="label">Fichiers réparés</span>
            <strong className="good">{outcome.repaired_files.length}</strong>
          </div>
          <div className="card">
            <span className="label">Non récupérable</span>
            <strong className={lost.length > 0 ? "bad" : undefined}>{lost.length}</strong>
          </div>
        </div>
      )}

      {phase === "done" && wrote && lost.length > 0 && (
        <div role="alert" className="notice bad stacked">
          <strong>
            {lost.length === 1
              ? `${fileName(lost[0])} n'a pas pu être réparé`
              : `${lost.length} fichiers n'ont pas pu être réparés`}
          </strong>
          <span className="soft-bad">
            Trop de morceaux manquaient pour la réserve de secours. Si vous avez une autre copie de cette archive
            ou une sauvegarde, restaurez {lost.length === 1 ? "ce fichier" : "ces fichiers"} depuis celle-ci. Tous
            les autres fichiers sont intacts.
          </span>
        </div>
      )}

      {rows.length > 0 && (
        <div className="table-wrap">
          <table className="grid">
            <thead>
              <tr>
                <th scope="col">Fichier</th>
                <th scope="col">Problème</th>
                <th scope="col">Résultat</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.file}>
                  <td title={r.file}>{fileName(r.file)}</td>
                  <td className="soft">abîmé</td>
                  <td className={r.ok ? "good-text" : "bad-text"}>{r.ok ? "Réparé ✓" : "Non récupérable"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {phase === "done" && (
        <div className="actions-row">
          <button type="button" className="primary" onClick={onCheckAgain}>
            Contrôler à nouveau
          </button>
          <button type="button" onClick={onLibrary}>
            Retour à mes archives
          </button>
        </div>
      )}

      {outcome && (
        <details className="tech">
          <summary>Détails techniques</summary>
          <span className="mono">
            {outcome.damaged_chunks.length} morceaux abîmés avant · {outcome.patched_shards} blocs réécrits · copies
            de l'index de fin restaurées : {outcome.trailer_copies_restored}
            {outcome.backup_path && <> · copie de sécurité : {outcome.backup_path}</>}
          </span>
        </details>
      )}
    </section>
  );
}
