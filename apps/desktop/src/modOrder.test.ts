import { describe, expect, it } from "vitest";
import { reorderProfileMods, type ModMoveDirection } from "./modOrder";

const mods = ["a", "b", "c", "d"].map((id, index) => ({
  id, priority: index * 10 - 20, enabled: id !== "b", variantId: id + "-variant",
}));

describe("profile priority controls", () => {
  it.each<[ModMoveDirection, string, string[]]>([
    ["earlier", "c", ["a", "c", "b", "d"]],
    ["later", "b", ["a", "c", "b", "d"]],
    ["first", "d", ["d", "a", "b", "c"]],
    ["last", "a", ["b", "c", "d", "a"]],
  ])("%s moves only the selected mod and normalizes priorities", (direction, id, expected) => {
    const result = reorderProfileMods(mods, id, direction);
    expect(result.map((mod) => mod.id)).toEqual(expected);
    expect(result.map((mod) => mod.priority)).toEqual([0, 1, 2, 3]);
    for (const mod of result) {
      const original = mods.find((item) => item.id === mod.id)!;
      expect(mod.enabled).toBe(original.enabled);
      expect(mod.variantId).toBe(original.variantId);
    }
    expect(mods.map((mod) => mod.id)).toEqual(["a", "b", "c", "d"]);
  });
  it("treats endpoints, missing IDs, empty and single-mod profiles as no-ops", () => {
    for (const direction of ["earlier", "first"] as const)
      expect(reorderProfileMods(mods, "a", direction)).toEqual(mods);
    for (const direction of ["later", "last"] as const)
      expect(reorderProfileMods(mods, "d", direction)).toEqual(mods);
    for (const direction of ["earlier", "later", "first", "last"] as const) {
      expect(reorderProfileMods([], "a", direction)).toEqual([]);
      expect(reorderProfileMods([mods[0]], "a", direction)).toEqual([mods[0]]);
    }
    expect(reorderProfileMods(mods, "missing", "first")).toEqual(mods);
  });
});
