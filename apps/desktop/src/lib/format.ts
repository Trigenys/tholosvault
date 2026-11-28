// Mise en forme des chiffres renvoyés par le cœur (présentation seulement).

const UNITS = ["o", "Kio", "Mio", "Gio", "Tio"];

/** Taille lisible en unités binaires, à la française (`1,5 Mio`). */
export function formatBytes(n: number): string {
  if (n < 1024) return `${n} o`;
  let v = n;
  let u = 0;
  while (v >= 1024 && u < UNITS.length - 1) {
    v /= 1024;
    u += 1;
  }
  return `${v.toLocaleString("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 })} ${UNITS[u]}`;
}

/** Ratio de compression (`2,35×`), tiret si absent. */
export function formatRatio(r: number | null): string {
  if (r === null) return "—";
  return `${r.toLocaleString("fr-FR", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}×`;
}

/** Racine abrégée pour les listes : 12 premiers caractères hexadécimaux. */
export function shortRoot(hex: string): string {
  return hex.length > 12 ? `${hex.slice(0, 12)}…` : hex;
}
