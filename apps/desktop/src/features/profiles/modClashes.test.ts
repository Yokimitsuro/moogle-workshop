import { describe, expect, it } from "vitest";
import type { ModClash, ProfileModSummary } from "../../types";
import { clashNotes } from "./modClashes";

const mod = (id: string, enabled = true): ProfileModSummary =>
  ({ id, name: `Mod ${id}`, version: "1.0.0", variantId: "default", enabled, priority: 0, options: [] });
const clash = (modId: string, winnerId: string, files: number): ModClash => ({ modId, winnerId, files, total: 10 });

describe("mods that change the same files", () => {
  const clashes = [clash("c", "a", 2), clash("c", "b", 5), clash("b", "a", 10)];

  it("names the mods that win, the one that takes the most first", () => {
    const mods = ["a", "b", "c"].map((id) => mod(id));
    expect(clashNotes("c", clashes, mods)).toEqual([
      { winner: "Mod b", files: 5, total: 10 },
      { winner: "Mod a", files: 2, total: 10 },
    ]);
    expect(clashNotes("a", clashes, mods)).toEqual([]);
  });

  it("forgets the mods that were just turned off or removed", () => {
    expect(clashNotes("c", clashes, [mod("a"), mod("b", false), mod("c")])).toHaveLength(1);
    expect(clashNotes("c", clashes, [mod("c")])).toEqual([]);
    expect(clashNotes("c", clashes, [mod("a"), mod("b"), mod("c", false)])).toEqual([]);
  });
});
