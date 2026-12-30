import { afterEach, describe, expect, it, vi } from "vitest";
import { putFirst, readFavorites, toggleFavorite } from "./favorites";

afterEach(() => vi.unstubAllGlobals());

describe("the favorites", () => {
  it("are read without what is damaged", () => {
    const nothing = { mods: [], tools: [] };
    for (const raw of [null, "", "null", "[]", "{", '{"mods":"camera"}']) expect(readFavorites(raw)).toEqual(nothing);
    expect(readFavorites('{"mods":["camera",3,"camera"],"tools":["aqua/editor"]}'))
      .toEqual({ mods: ["camera"], tools: ["aqua/editor"] });
  });
  it("are saved when they change", () => {
    const setItem = vi.fn();
    vi.stubGlobal("localStorage", { setItem });
    toggleFavorite("mods", "camera");
    toggleFavorite("tools", "aqua/editor");
    toggleFavorite("mods", "camera");
    toggleFavorite("tools", "aqua/editor");
    expect(setItem.mock.calls.map(([, saved]) => readFavorites(saved as string))).toEqual([
      { mods: ["camera"], tools: [] }, { mods: ["camera"], tools: ["aqua/editor"] },
      { mods: [], tools: ["aqua/editor"] }, { mods: [], tools: [] },
    ]);
  });
  it("go first, and nothing else changes its place", () => {
    expect(putFirst([1, 2, 3, 4, 5], (number) => number % 2 === 0)).toEqual([2, 4, 1, 3, 5]);
  });
});
