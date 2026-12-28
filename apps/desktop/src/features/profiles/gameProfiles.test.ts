import { describe, expect, it } from "vitest";
import { chosenGameProfile, profilesForGame, readGameProfileChoices, seedGameProfileChoices } from "./gameProfiles";
import type { ProductSlot, ProfileSummary } from "../../types";

const product: ProductSlot = { id: "kh-1.5-2.5", displayName: "Collection",
  games: ["kh1-final-mix", "kh2-final-mix"], installations: [] };
const profile: ProfileSummary = { id: "audio", name: "Audio", gameId: "kh1-final-mix",
  productId: product.id, edition: "pc-hd-1.5-2.5", mods: [] };

describe("per-game launch profiles", () => {
  it("separates games within a collection and rejects legacy or incompatible profiles", () => {
    const candidates = [profile, { ...profile, id: "kh2", gameId: "kh2-final-mix" },
      { ...profile, gameId: null }, { ...profile, edition: "other" },
      { ...profile, productId: "custom" as const }];
    expect(profilesForGame(candidates, product, "kh1-final-mix")).toEqual([profile]);
    expect(profilesForGame(candidates, product, "kh3-remind")).toEqual([]);
  });
  it("remembers each game's own choice and does not substitute a deleted profile", () => {
    const choices = readGameProfileChoices('{"kh1-final-mix":"audio","kh2-final-mix":"other"}');
    expect(chosenGameProfile([profile], choices, "kh1-final-mix")).toEqual(profile);
    expect(chosenGameProfile([], choices, "kh1-final-mix")).toBeNull();
    expect(chosenGameProfile([profile], { "kh1-final-mix": "deleted" }, "kh1-final-mix")).toBeNull();
  });
  it("uses one source of truth for library and profile badges, including no-profile", () => {
    const choices = { "kh1-final-mix": null };
    expect(chosenGameProfile([profile], choices, "kh1-final-mix")).toBeNull();
    expect(chosenGameProfile([profile], choices, "kh1-final-mix")?.id === profile.id).toBe(false);
    expect(chosenGameProfile([profile], {}, "kh1-final-mix")).toBeNull();
  });
  it("keeps an independent active profile per game, clearing only the chosen game", () => {
    const kh2 = { ...profile, id: "kh2", gameId: "kh2-final-mix" };
    const profiles = [profile, kh2];
    const choices = { "kh1-final-mix": profile.id, "kh2-final-mix": kh2.id };
    expect(chosenGameProfile(profiles, choices, "kh1-final-mix")).toEqual(profile);
    expect(chosenGameProfile(profiles, choices, "kh2-final-mix")).toEqual(kh2);
    const cleared = { ...choices, "kh1-final-mix": null };
    expect(chosenGameProfile(profiles, cleared, "kh1-final-mix")).toBeNull();
    expect(chosenGameProfile(profiles, cleared, "kh2-final-mix")).toEqual(kh2);
  });
  it("seeds legacy selection once without overwriting an explicit no-profile choice", () => {
    expect(seedGameProfileChoices({}, [profile], profile.id)).toEqual({ "kh1-final-mix": profile.id });
    expect(seedGameProfileChoices({ "kh1-final-mix": null }, [profile], profile.id))
      .toEqual({ "kh1-final-mix": null });
    expect(seedGameProfileChoices({}, [{ ...profile, gameId: null }], profile.id)).toEqual({});
  });
  it("ignores corrupt storage", () => {
    for (const value of [null, "bad json", "[]", "42", "null"]) expect(readGameProfileChoices(value)).toEqual({});
    expect(readGameProfileChoices('{"kh1-final-mix":12,"kh2-final-mix":null}')).toEqual({ "kh2-final-mix": null });
  });
});
