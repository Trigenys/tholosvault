import type { ArchiveStatus, LibraryItem } from "./api";
import { formatAgo } from "./format";

/** « 3 fichiers abîmés », « 1 partie abîmée » (réserve seule touchée). */
export function damagePhrase(files: number, chunks: number): string {
  if (files > 0) return `${files} fichier${files > 1 ? "s" : ""} abîmé${files > 1 ? "s" : ""}`;
  return `${chunks} partie${chunks > 1 ? "s" : ""} abîmée${chunks > 1 ? "s" : ""}`;
}

/** « Dernier contrôle » (écrans 1 et 4) : quand, et ce qu'il a trouvé. */
export function lastCheckText(item: Pick<LibraryItem, "last_check" | "stale">, now?: number): string {
  const c = item.last_check;
  if (!c) return "pas encore contrôlée";
  const when = formatAgo(c.at, now);
  if (item.stale) return `${when} · modifiée depuis, à contrôler`;
  if (c.healthy) return `${when} · tout va bien`;
  return `${when} · ${damagePhrase(c.affected_files, c.damaged_chunks)}`;
}

/** Pastille d'état rangée par le cœur (hors « ouverte comme lecteur ») : libellé de la maquette et ton. */
export function statusPill(status: ArchiveStatus): { label: string; tone: "ok" | "bad" | "neutral" } {
  switch (status) {
    case "healthy":
      return { label: "En bon état", tone: "ok" };
    case "needs_repair":
      return { label: "À réparer", tone: "bad" };
    case "unreadable":
      return { label: "Ne s'ouvre plus", tone: "bad" };
    default:
      return { label: "À contrôler", tone: "neutral" };
  }
}
