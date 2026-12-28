import { describe, expect, it } from "vitest";
import { compatibleVariant, modsForGame, profilesUsingRelease } from "./gameScope";
import type { ModSummary, ProfileSummary } from "../../types";

const mod: ModSummary = {
  id: "kh1.audio", version: "1.0.0", name: "KH1 audio",
  authors: ["Test"], path: "/test.khmod",
  variants: [{
    id: "kh1", games: ["kh1-final-mix"],
    editions: ["pc-hd-1.5-2.5"], operationCount: 1,
  }],
};
const profile: ProfileSummary = {
  id: "test", name: "KH2", productId: "kh-1.5-2.5",
  edition: "pc-hd-1.5-2.5", gameId: "kh2-final-mix", mods: [],
};

describe("game-scoped mods", () => {
  it("lists every affected profile for the exact release, including disabled selections", () => {
    const selection = { id: mod.id, version: mod.version, name: mod.name, variantId: "kh1", enabled: false, priority: 0 };
    const first = { ...profile, id: "first", mods: [selection] };
    const second = { ...profile, id: "second", mods: [{ ...selection, enabled: true }] };
    const otherVersion = { ...profile, id: "new", mods: [{ ...selection, version: "2.0.0" }] };
    expect(profilesUsingRelease([first, second, otherVersion, profile], mod)).toEqual([first, second]);
  });
  it("does not assign KH1 mods to KH2 despite their shared collection", () => {
    expect(compatibleVariant(mod, profile)).toBeUndefined();
    expect(compatibleVariant(mod, { ...profile, gameId: "kh1-final-mix" })?.id).toBe("kh1");
  });
  it("filters mods by title and preserves the all-games view", () => {
    expect(modsForGame([mod], "kh2-final-mix")).toEqual([]);
    expect(modsForGame([mod], "kh1-final-mix")).toEqual([mod]);
    expect(modsForGame([mod], "all")).toEqual([mod]);
  });
  it("requires a game on legacy profiles and still checks edition", () => {
    expect(compatibleVariant(mod, { ...profile, gameId: null })).toBeUndefined();
    expect(compatibleVariant(mod, {
      ...profile, gameId: "kh1-final-mix", edition: "other",
    })).toBeUndefined();
  });
});
