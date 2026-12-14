import { describe, expect, it } from "vitest";
import { ChunkMap, MAX_CELLS, reserveCells } from "./chunkMap";

describe("ChunkMap", () => {
  it("une case par morceau quand ils sont peu nombreux", () => {
    const map = new ChunkMap(5);
    expect(map.cells()).toEqual(["pending", "pending", "pending", "pending", "pending"]);
    map.apply([0, 1, 2], [1]);
    expect(map.cells()).toEqual(["intact", "damaged", "intact", "pending", "pending"]);
  });

  it("regroupe les morceaux au-delà de la limite et garde la trace d'un seul abîmé", () => {
    const map = new ChunkMap(28_416);
    expect(map.cellCount).toBe(MAX_CELLS);
    expect(map.cellOf(0)).toBe(0);
    expect(map.cellOf(28_415)).toBe(MAX_CELLS - 1);
    const all = Array.from({ length: 28_416 }, (_, i) => i);
    map.apply(all, [20_000]);
    const cells = map.cells();
    expect(cells.filter((c) => c === "damaged")).toHaveLength(1);
    expect(cells[map.cellOf(20_000)]).toBe("damaged");
    expect(cells.filter((c) => c === "intact")).toHaveLength(MAX_CELLS - 1);
  });

  it("archive vide : aucune case, aucun plantage", () => {
    const map = new ChunkMap(0);
    map.apply([0], [0]);
    expect(map.cells()).toEqual([]);
  });

  it("ignore un indice hors limites", () => {
    const map = new ChunkMap(2);
    map.apply([7], [7]);
    expect(map.cells()).toEqual(["pending", "pending"]);
  });
});

describe("reserveCells", () => {
  it("proportionnelle à la réserve, au moins une case", () => {
    expect(reserveCells(400, 5, 0)).toHaveLength(20);
    expect(reserveCells(3, 5, 0)).toEqual(["reserve"]);
    expect(reserveCells(400, 0, 0)).toEqual([]);
    expect(reserveCells(100, 3, 1)).toEqual(["reserve-damaged", "reserve", "reserve"]);
  });
});
