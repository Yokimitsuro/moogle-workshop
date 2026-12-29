import { describe, expect, it } from "vitest";
import { buildSearchIndex, searchLocal, searchTargetKey } from "./localSearch";
import type { ModSummary, ProductSlot, ProfileSummary } from "../../types";

const products: ProductSlot[] = [{
  id: "kh-1.5-2.5", displayName: "KH 1.5+2.5", installations: [],
  games: ["kh1-final-mix", "kh-re-chain-of-memories", "kh2-final-mix"],
}];
const mod: ModSummary = { id: "example.voices", version: "1.0.0", name: "Doblaje español", authors: ["Ecos"],
  path: "C:/packages/voices.khmod", variants: [{ id: "kh1", games: ["kh1-final-mix"], editions: [], operationCount: 1 }] };
const profile: ProfileSummary = { id: "profile-a", name: "日本語", gameId: "kh1-final-mix",
  productId: "kh-1.5-2.5", edition: "pc-hd-1.5-2.5", mods: [] };
const index = buildSearchIndex(products, [mod], [profile]);

describe("local search", () => {
  it("matches accents, mixed case, authors and Japanese profile names", () => {
    expect(searchLocal(index, "DOBLAJE espanol").results[0].target).toEqual({ kind: "mod", modId: mod.id, version: mod.version });
    expect(searchLocal(index, "ecos").results[0].title).toBe(mod.name);
    expect(searchLocal(index, "日本語").results[0].target).toEqual({ kind: "profile", profileId: profile.id, gameId: profile.gameId });
  });
  it("recognizes game aliases and routes to the specific collection and game", () => {
    expect(searchLocal(index, "recom").results[0].target).toEqual({ kind: "game", gameId: "kh-re-chain-of-memories", productId: "kh-1.5-2.5" });
    expect(searchLocal(index, "KH2").results[0].target).toEqual({ kind: "game", gameId: "kh2-final-mix", productId: "kh-1.5-2.5" });
  });
  it("keeps separate targets for identically named profiles and mod versions", () => {
    const duplicates = buildSearchIndex([], [mod, { ...mod, version: "2.0.0" }], [profile, { ...profile, id: "profile-b" }]);
    expect(new Set(duplicates.map((entry) => searchTargetKey(entry.target))).size).toBe(4);
  });
  it("finds the mods of the game folder", () => {
    const own = { folder: "HD PACK", name: "Texturas", author: null, description: null, enabled: true };
    const found = searchLocal(buildSearchIndex([], [], [], [own]), "hd pack").results;
    expect(found.map((entry) => entry.target)).toEqual([{ kind: "folder-mod", folder: "HD PACK" }]);
  });
  it("bounds results without mutating the input and handles empty/no results", () => {
    const many = buildSearchIndex([], [], Array.from({ length: 80 }, (_, i) => ({ ...profile, id: String(i) })));
    const snapshot = JSON.stringify(many);
    expect(searchLocal(many, "").results).toHaveLength(50);
    expect(searchLocal(many, "").total).toBe(80);
    expect(JSON.stringify(many)).toBe(snapshot);
    expect(searchLocal(index, "no-such-mod").results).toEqual([]);
    expect(searchLocal([], "").total).toBe(0);
  });
});
