import { useCallback, useEffect, useRef, useState } from "react";
import {
  archiveCheck,
  archiveCheckCancel,
  archiveOverview,
  errorMessage,
  type ArchiveOverview,
  type CheckEvent,
  type CheckMode,
  type CheckReport,
} from "../lib/api";
import { ChunkMap, reserveCells, type CellState } from "../lib/chunkMap";
import { formatCount, formatDuration } from "../lib/format";

interface Props {
  path: string;
  /** Retour à l'écran « Contenu d'une archive ». */
  onBack: () => void;
  /** Accès à l'écran « Réparer » ; absent tant que l'écran n'est pas branché. */
  onRepair?: () => void;
}

type Phase = "running" | "finished" | "cancelled" | "failed";

const MODES: { id: CheckMode; label: string }[] = [
  { id: "quick", label: "Rapide · quelques secondes" },
  { id: "full", label: "Complet · quelques minutes" },
];

const LEGEND: { state: CellState; label: string }[] = [
  { state: "intact", label: "Intact" },
  { state: "damaged", label: "Endommagé" },
  { state: "pending", label: "Pas encore contrôlé" },
  { state: "reserve", label: "Réserve de secours" },
];

const SOON = "Arrive dans une prochaine version de l'application.";

/** Écran « Contrôler l'archive » (maquette, écran 5). */
export default function Check({ path, onBack, onRepair }: Props) {
  const name = path.split(/[\\/]/).pop() ?? path;
  const [mode, setMode] = useState<CheckMode>("full");
  const [phase, setPhase] = useState<Phase>("running");
  const [overview, setOverview] = useState<ArchiveOverview | null>(null);
  const [report, setReport] = useState<CheckReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [progress, setProgress] = useState({ done: 0, planned: 0 });
  const [cells, setCells] = useState<CellState[]>([]);
  const map = useRef<ChunkMap | null>(null);
  const running = useRef(false);
  const alive = useRef(true);

  const onEvent = useCallback((e: CheckEvent) => {
    if (!alive.current) return;
    switch (e.event) {
      case "started":
        map.current = new ChunkMap(e.chunk_count);
        setCells(map.current.cells());
        setProgress({ done: 0, planned: e.planned });
        break;
      case "progress":
        map.current?.apply(e.checked, e.damaged);
        if (map.current) setCells(map.current.cells());
        setProgress({ done: e.done, planned: e.planned });
        break;
      default:
        break;
    }
  }, []);

  const start = useCallback(
    (m: CheckMode) => {
      running.current = true;
      setPhase("running");
      setReport(null);
      setError(null);
      setProgress({ done: 0, planned: 0 });
      archiveCheck(path, m, onEvent)
        .then((r) => {
          if (!alive.current) return;
          if (r === null) {
            setPhase("cancelled");
          } else {
            setReport(r);
            setPhase("finished");
          }
        })
        .catch((e) => {
          if (!alive.current) return;
          setError(errorMessage(e));
          setPhase("failed");
        })
        .finally(() => {
          running.current = false;
        });
    },
    [path, onEvent],
  );

  // Contrôle complet lancé à l'arrivée (choix par défaut de la maquette).
  // Le délai évite un double lancement sous React.StrictMode ; quitter
  // l'écran pendant un contrôle l'annule.
  useEffect(() => {
    alive.current = true;
    const timer = window.setTimeout(() => start("full"), 0);
    archiveOverview(path)
      .then((o) => alive.current && setOverview(o))
      .catch(() => undefined);
    return () => {
      alive.current = false;
      window.clearTimeout(timer);
      if (running.current) void archiveCheckCancel(path).catch(() => undefined);
    };
  }, [path, start]);

  const choose = (m: CheckMode) => {
    if (running.current || m === mode) return;
    setMode(m);
    start(m);
  };

  const cancel = () => {
    void archiveCheckCancel(path).catch(() => undefined);
  };

  const damaged = report?.damaged_chunks.length ?? 0;
  const needsRepair =
    report !== null &&
    (!report.healthy || report.damaged_parity_shards > 0 || report.damaged_trailer_copies > 0);
  const canRepair = needsRepair && report.repairable;
  const reserve =
    overview && report
      ? reserveCells(cells.length, overview.parity_percent, report.damaged_parity_shards)
      : overview && overview.parity_bytes > 0
        ? reserveCells(cells.length, overview.parity_percent, 0)
        : [];
  const shown = [...cells, ...reserve];
  const legend = LEGEND.filter((l) =>
    l.state === "reserve" ? reserve.length > 0 : l.state === "pending" ? cells.includes("pending") : true,
  );
  const otherFiles = overview && report ? overview.files - report.affected_files.length : null;

  return (
    <section className="screen">
      <button type="button" className="back" onClick={onBack}>
        ← {name}
      </button>
      <header className="screen-header">
        <div className="titles">
          <h1>Contrôler {name}</h1>
          <span className="lead">On relit toute l'archive pour vérifier que rien n'est abîmé.</span>
        </div>
        <div role="radiogroup" aria-label="Type de contrôle" className="segmented">
          {MODES.map((m) => (
            <label key={m.id}>
              <input
                type="radio"
                name="check-mode"
                checked={mode === m.id}
                disabled={phase === "running"}
                onChange={() => choose(m.id)}
              />
              {m.label}
            </label>
          ))}
        </div>
      </header>

      {phase === "running" && (
        <div role="status" className="notice">
          <span className="dot pending" aria-hidden="true" />
          <span className="grow">
            {progress.planned > 0 ? (
              <>
                Contrôle en cours : {formatCount(progress.done)} parties sur {formatCount(progress.planned)}.
              </>
            ) : (
              <>Préparation du contrôle…</>
            )}
          </span>
          <button type="button" onClick={cancel}>
            Annuler
          </button>
        </div>
      )}

      {phase === "cancelled" && (
        <div role="status" className="notice">
          <span className="grow">Contrôle annulé. L'archive n'a pas été modifiée.</span>
          <button type="button" onClick={() => start(mode)}>
            Relancer le contrôle
          </button>
        </div>
      )}

      {phase === "failed" && (
        <p role="alert" className="banner">
          {error}
        </p>
      )}

      {phase === "finished" && report && !needsRepair && (
        <div role="status" className="notice ok">
          <span className="dot ok" aria-hidden="true" />
          <span className="grow">{report.message}</span>
        </div>
      )}

      {phase === "finished" && report && needsRepair && (
        <div role="alert" className="notice bad">
          <span className="dot bad" aria-hidden="true" />
          <span className="grow">
            {damaged > 0 ? (
              <>
                <strong>
                  {formatCount(damaged)} partie{damaged > 1 ? "s" : ""} endommagée{damaged > 1 ? "s" : ""} sur{" "}
                  {formatCount(report.chunk_count)}.
                </strong>{" "}
                {report.repairable
                  ? "Bonne nouvelle : la réserve de secours permet de les réparer."
                  : "La réserve de secours ne suffit pas : restaurez ces fichiers depuis une autre copie de l'archive."}
              </>
            ) : (
              report.message
            )}
          </span>
          {canRepair && (
            <button
              type="button"
              className="danger"
              onClick={onRepair}
              disabled={!onRepair}
              title={onRepair ? undefined : SOON}
            >
              Réparer
            </button>
          )}
        </div>
      )}

      {report && (
        <div className="cards three">
          <div className="card">
            <span className="label">Parties intactes</span>
            <strong className="good">{formatCount(report.chunks_checked - damaged)}</strong>
          </div>
          <div className="card">
            <span className="label">Parties endommagées</span>
            <strong className={damaged > 0 ? "bad" : undefined}>{formatCount(damaged)}</strong>
          </div>
          <div className="card">
            <span className="label">Durée du contrôle</span>
            <strong>{formatDuration(report.elapsed_ms)}</strong>
          </div>
        </div>
      )}

      <div className="split">
        <section aria-label="Vue d'ensemble" className="panel wide">
          <h2>Vue d'ensemble</h2>
          <span className="muted small">
            Chaque case représente un petit morceau de l'archive.
            {report && damaged === 0 && " Tout ce qui a été contrôlé est vert."}
            {report &&
              damaged > 0 &&
              ` Presque tout est vert : seule${damaged > 1 ? "s" : ""} ${formatCount(damaged)} partie${damaged > 1 ? "s posent" : " pose"} problème.`}
          </span>
          <div
            className="chunk-map"
            role="img"
            aria-label={`Carte de l'archive : ${cells.filter((c) => c === "intact").length} cases intactes, ${cells.filter((c) => c === "damaged").length} endommagées, ${cells.filter((c) => c === "pending").length} pas encore contrôlées.`}
          >
            {shown.map((state, i) => (
              <span key={i} className={`cell ${state}`} />
            ))}
          </div>
          <div className="legend">
            {legend.map((l) => (
              <span key={l.state}>
                <span className={`cell ${l.state}`} aria-hidden="true" />
                {l.label}
              </span>
            ))}
          </div>
        </section>

        <section aria-label="Fichiers touchés" className="panel side">
          <h2>Fichiers touchés</h2>
          {!report && <span className="muted small">La liste s'affiche à la fin du contrôle.</span>}
          {report && report.affected_files.length === 0 && (
            <span className="muted small">Aucun fichier touché.</span>
          )}
          {report && report.affected_files.length > 0 && (
            <ul className="files">
              {report.affected_files.map((f) => (
                <li key={f}>
                  <span title={f}>{f.split("/").pop()}</span>
                  <span className="bad-text">abîmé</span>
                </li>
              ))}
            </ul>
          )}
          {report && report.affected_files.length > 0 && otherFiles !== null && otherFiles > 0 && (
            <span className="muted small">
              {otherFiles > 1
                ? `Les ${formatCount(otherFiles)} autres fichiers sont intacts.`
                : "L'autre fichier est intact."}
            </span>
          )}
        </section>
      </div>

      {report && (
        <details className="tech">
          <summary>Détails techniques</summary>
          <span className="mono">
            Mode {report.mode === "full" ? "complet" : "rapide"}
            {report.escalated && " (passé en complet : bloc de données abîmé)"} ·{" "}
            {formatCount(report.chunks_checked)} morceaux vérifiés sur {formatCount(report.chunk_count)} · empreinte de
            l'archive {report.archive_root_ok ? "conforme" : "non conforme"} · blocs de parité abîmés :{" "}
            {report.damaged_parity_shards} · copies de l'index de fin abîmées : {report.damaged_trailer_copies}
          </span>
        </details>
      )}
    </section>
  );
}
