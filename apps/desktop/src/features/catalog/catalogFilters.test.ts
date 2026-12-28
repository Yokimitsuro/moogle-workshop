import { describe, expect, it } from "vitest";
import { catalogOwner, catalogTitle, defaultCatalogFilters, filterCatalog, isInLibrary } from "./catalogFilters";
import type { CatalogMod } from "../../types";

const mod = (repository: string, extra: Partial<CatalogMod> = {}): CatalogMod => ({
  repository, description: null, games: ["kh2-final-mix"], stars: 0, updatedAt: "2026-01-01T00:00:00Z",
  packageId: "external.github.com." + repository.toLowerCase().replace("/", "."), linkOnly: false, ...extra,
});
const camera = mod("Sora/KH2-Style_Camera", { games: ["kh1-final-mix"], stars: 3, description: "Cámara libre" });
const voices = mod("Fotia/French-Voices", { stars: 9, updatedAt: "2025-05-01T00:00:00Z" });
const buttons = mod("Aqua/Buttons", { updatedAt: "2026-06-01T00:00:00Z" });
const all = [camera, voices, buttons];

describe("mod catalog", () => {
  it("turns a repository name into a title and its author", () => {
    expect(catalogTitle("Zurphing/LUA_Multiple--Menus")).toBe("LUA Multiple Menus");
    expect(catalogTitle("Sora/---")).toBe("---");
    expect(catalogOwner("Zurphing/LUA_Menus")).toBe("Zurphing");
  });
  it("filters by game and orders by date or stars", () => {
    expect(filterCatalog(all, defaultCatalogFilters)).toEqual([buttons, camera, voices]);
    expect(filterCatalog(all, { ...defaultCatalogFilters, order: "popular" })).toEqual([voices, camera, buttons]);
    expect(filterCatalog(all, { ...defaultCatalogFilters, game: "kh1-final-mix" })).toEqual([camera]);
  });
  it("finds every word in the name, author or description, ignoring case and accents", () => {
    const find = (query: string) => filterCatalog(all, { ...defaultCatalogFilters, query });
    expect(find("style camera")).toEqual([camera]);
    expect(find("  camara SORA ")).toEqual([camera]);
    expect(find("french-voices")).toEqual([voices]);
    expect(find("camera voices")).toEqual([]);
  });
  it("recognizes a mod of the library without confusing similar names", () => {
    expect(isInLibrary(buttons, [{ id: "external.github.com.aqua.buttons.kh2-final-mix" }])).toBe(true);
    expect(isInLibrary(buttons, [{ id: "external.github.com.aqua.buttons.extra.kh2-final-mix" }])).toBe(false);
    expect(isInLibrary(buttons, [{ id: "external.github.com.aqua.buttons2.kh2-final-mix" }])).toBe(false);
  });
});
