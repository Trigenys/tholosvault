// Mise en forme des chiffres renvoyés par le cœur (présentation seulement).
// Vocabulaire et unités : docs/produit/maquette-desktop.md (Go, Mo, Ko ; « place gagnée »).
import type { ArchiveOverview } from "./api";

const UNITS = ["o", "Ko", "Mo", "Go", "To"];

/** Taille lisible en unités décimales, à la française (`1,1 Go`, `640 Ko`). */
export function formatBytes(n: number): string {
  if (n < 1000) return `${n} o`;
  let v = n;
  let u = 0;
  while (v >= 1000 && u < UNITS.length - 1) {
    v /= 1000;
    u += 1;
  }
  const digits = v < 10 ? 1 : 0;
  return `${v.toLocaleString("fr-FR", { minimumFractionDigits: digits, maximumFractionDigits: digits })} ${UNITS[u]}`;
}

/** Part du disque économisée par rapport au contenu d'origine, en % entier ; `null` si non calculable. */
export function savedPercent(o: Pick<ArchiveOverview, "archive_bytes" | "logical_bytes">): number | null {
  if (o.logical_bytes <= 0) return null;
  return Math.max(0, Math.round((1 - o.archive_bytes / o.logical_bytes) * 100));
}

/** « 37 % », ou tiret si non calculable. */
export function formatSaved(o: Pick<ArchiveOverview, "archive_bytes" | "logical_bytes">): string {
  const p = savedPercent(o);
  return p === null ? "—" : `${p} %`;
}

/** Libellé de la réserve de secours (parité), pour les détails techniques. */
export function formatReserve(o: Pick<ArchiveOverview, "parity_bytes" | "parity_percent">): string {
  if (o.parity_bytes === 0) return "aucune";
  return `${o.parity_percent.toLocaleString("fr-FR", { maximumFractionDigits: 1 })} %`;
}

/** Durée lisible : « moins d'une seconde », « 48 s », « 3 min 12 s », « 1 h 05 min ». */
export function formatDuration(ms: number): string {
  if (ms < 1000) return "moins d'une seconde";
  const total = Math.round(ms / 1000);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) return `${h} h ${String(m).padStart(2, "0")} min`;
  if (m > 0) return s > 0 ? `${m} min ${s} s` : `${m} min`;
  return `${s} s`;
}

/** Nombre à la française (`28 416`). */
export function formatCount(n: number): string {
  return n.toLocaleString("fr-FR");
}

/**
 * Moment passé, en phrase simple : « à l'instant », « il y a 5 min », « il y a 2 h »,
 * « hier », « il y a 12 jours ». `at` et `now` en secondes depuis l'époque Unix.
 */
export function formatAgo(at: number, now: number = Date.now() / 1000): string {
  const s = Math.max(0, Math.floor(now - at));
  if (s < 60) return "à l'instant";
  if (s < 3600) return `il y a ${Math.floor(s / 60)} min`;
  if (s < 86_400) return `il y a ${Math.floor(s / 3600)} h`;
  const days = Math.floor(s / 86_400);
  if (days === 1) return "hier";
  if (days < 60) return `il y a ${days} jours`;
  const months = Math.floor(days / 30);
  if (months < 24) return `il y a ${months} mois`;
  return `il y a ${Math.floor(days / 365)} ans`;
}
