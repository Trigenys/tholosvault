import { describe, expect, it } from "vitest";
import { entries } from "../test/fixtures";
import { formatBytes, formatReserve, formatSaved, savedPercent } from "./format";
import { buildTree } from "./tree";

describe("buildTree", () => {
  it("regroupe les chemins en dossiers, dossiers d'abord, avec tailles cumulées", () => {
    const tree = buildTree(entries);
    expect(tree.map((n) => n.name)).toEqual(["saves", "readme.txt"]);
    const saves = tree[0];
    expect(saves.entry).toBeUndefined();
    expect(saves.files).toBe(2);
    expect(saves.size).toBe(600_000);
    expect(saves.children.map((n) => n.path)).toEqual(["saves/slot1", "saves/copie.bin"]);
    expect(saves.children[0].children[0].entry?.chunks).toBe(3);
  });

  it("renvoie une liste vide pour une archive vide", () => {
    expect(buildTree([])).toEqual([]);
  });
});

describe("format", () => {
  it("met en forme les tailles en unités de la maquette (Ko, Mo, Go)", () => {
    expect(formatBytes(512)).toBe("512 o");
    expect(formatBytes(1_200)).toBe("1,2 Ko");
    expect(formatBytes(640_000)).toBe("640 Ko");
    expect(formatBytes(1_100_000_000)).toBe("1,1 Go");
    expect(formatBytes(38_000_000_000)).toBe("38 Go");
  });

  it("calcule la place gagnée, sans valeur négative", () => {
    expect(savedPercent({ archive_bytes: 1_100, logical_bytes: 4_800 })).toBe(77);
    expect(formatSaved({ archive_bytes: 5_000, logical_bytes: 4_800 })).toBe("0 %");
    expect(formatSaved({ archive_bytes: 10, logical_bytes: 0 })).toBe("—");
  });

  it("décrit la réserve de secours", () => {
    expect(formatReserve({ parity_bytes: 0, parity_percent: 0 })).toBe("aucune");
    expect(formatReserve({ parity_bytes: 1, parity_percent: 4.2 })).toBe("4,2 %");
  });
});
