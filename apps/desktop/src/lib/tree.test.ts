import { describe, expect, it } from "vitest";
import { entries } from "../test/fixtures";
import { formatBytes, formatRatio, shortRoot } from "./format";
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
  it("met en forme tailles, ratio et racine abrégée", () => {
    expect(formatBytes(512)).toBe("512 o");
    expect(formatBytes(1536).replace(/\s/g, " ")).toBe("1,5 Kio");
    expect(formatRatio(2.345)).toBe("2,35×");
    expect(formatRatio(null)).toBe("—");
    expect(shortRoot("ab".repeat(32))).toBe("abababababab…");
  });
});
