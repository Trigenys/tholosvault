// Carte des parties d'une archive pour l'écran « Contrôler l'archive »
// (maquette, écran 5) : chaque case regroupe une plage contiguë de morceaux,
// pour que l'affichage reste léger quel que soit leur nombre.

/** Nombre maximal de cases affichées (40 colonnes × 10 lignes). */
export const MAX_CELLS = 400;

/** État d'une case : abîmée l'emporte sur intacte, qui l'emporte sur « pas encore contrôlée ». */
export type CellState = "intact" | "damaged" | "pending" | "reserve" | "reserve-damaged";

export class ChunkMap {
  readonly chunkCount: number;
  readonly cellCount: number;
  private readonly checked: Uint32Array;
  private readonly damaged: Uint8Array;

  constructor(chunkCount: number, maxCells = MAX_CELLS) {
    this.chunkCount = Math.max(0, chunkCount);
    this.cellCount = Math.min(this.chunkCount, maxCells);
    this.checked = new Uint32Array(this.cellCount);
    this.damaged = new Uint8Array(this.cellCount);
  }

  /** Case qui contient le morceau `index`. */
  cellOf(index: number): number {
    return Math.min(this.cellCount - 1, Math.floor((index * this.cellCount) / this.chunkCount));
  }

  /** Enregistre un lot de morceaux contrôlés, dont certains abîmés. */
  apply(checked: number[], damaged: number[]): void {
    if (this.cellCount === 0) return;
    for (const i of checked) if (i < this.chunkCount) this.checked[this.cellOf(i)] += 1;
    for (const i of damaged) if (i < this.chunkCount) this.damaged[this.cellOf(i)] = 1;
  }

  /** États des cases de contenu, dans l'ordre de l'archive. */
  cells(): CellState[] {
    return Array.from({ length: this.cellCount }, (_, c) =>
      this.damaged[c] ? "damaged" : this.checked[c] > 0 ? "intact" : "pending",
    );
  }
}

/**
 * Cases de la réserve de secours, ajoutées après le contenu en proportion de
 * sa taille (au moins une si l'archive en a une) ; les `damaged` premières
 * sont marquées abîmées.
 */
export function reserveCells(contentCells: number, reservePercent: number, damaged: number): CellState[] {
  if (reservePercent <= 0 || contentCells === 0) return [];
  const n = Math.max(1, Math.round((contentCells * reservePercent) / 100));
  return Array.from({ length: n }, (_, i) => (i < damaged ? "reserve-damaged" : "reserve"));
}
