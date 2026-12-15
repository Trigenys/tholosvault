import { describe, expect, it } from "vitest";
import { formatAgo } from "./format";

describe("formatAgo", () => {
  const now = 1_800_000_000;
  it("dit le moment passé en phrase simple", () => {
    expect(formatAgo(now - 20, now)).toBe("à l'instant");
    expect(formatAgo(now - 5 * 60, now)).toBe("il y a 5 min");
    expect(formatAgo(now - 2 * 3600, now)).toBe("il y a 2 h");
    expect(formatAgo(now - 86_400 - 1, now)).toBe("hier");
    expect(formatAgo(now - 12 * 86_400, now)).toBe("il y a 12 jours");
    expect(formatAgo(now - 90 * 86_400, now)).toBe("il y a 3 mois");
    expect(formatAgo(now - 800 * 86_400, now)).toBe("il y a 2 ans");
  });
  it("ne rend jamais une date future", () => {
    expect(formatAgo(now + 3600, now)).toBe("à l'instant");
  });
});
