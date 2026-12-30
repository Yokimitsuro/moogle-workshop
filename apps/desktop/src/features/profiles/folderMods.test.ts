import { describe, expect, it } from "vitest";
import type { FolderMod, ProfileSummary } from "../../types";
import { allFolderMods, folderModsGame, folderModsIn, listedMods, needsFirstProfile } from "./folderMods";

const found: FolderMod[] = [
  { folder: "Cloud", name: "Cloud (KH1)", author: null, description: null, enabled: true },
  { folder: "HD PACK", name: "HD PACK", author: null, description: null, enabled: false },
];
const profile: ProfileSummary = {
  id: "days", name: "Days", gameId: folderModsGame, productId: "kh-days-port", edition: "pc-days-port", mods: [],
};

describe("mods that the player put in the game", () => {
  it("are as the player left them until the profile says something else", () => {
    const enabled = (one: ProfileSummary) => folderModsIn(one, found).map((mod) => mod.enabled);
    expect(enabled(profile)).toEqual([true, false]);
    expect(enabled({ ...profile, folderMods: { Cloud: false, "HD PACK": true, Gone: true } })).toEqual([false, true]);
    expect(enabled({ ...profile, gameId: "kh-coded" })).toEqual([]);
  });

  it("share one list with the mods of the profile", () => {
    const mod = (id: string, priority: number) => ({ id, version: "1.0.0", name: id, variantId: "a", enabled: true, priority });
    const names = (folderOrder?: Record<string, number>) => {
      const mods = [mod("top", 1), mod("low", 2)];
      return listedMods({ ...profile, mods, folderOrder }, found)
        .map((one) => "folder" in one ? one.folder.folder : one.package.id);
    };
    expect(names()).toEqual(["top", "low", "Cloud", "HD PACK"]);
    expect(names({ "HD PACK": 0, Gone: 1 })).toEqual(["HD PACK", "top", "low", "Cloud"]);
    expect(names({ "HD PACK": 3, Cloud: 4 })).toEqual(["top", "low", "HD PACK", "Cloud"]);
  });

  it("are listed once with the game in two places", () => {
    const other = { ...found[0], folder: "Other" };
    const names = allFolderMods({ "C:/a": found, "D:/b": [found[0], other] }).map((mod) => mod.folder);
    expect(names).toEqual(["Cloud", "HD PACK", "Other"]);
    expect(allFolderMods({})).toEqual([]);
  });

  it("get a first profile only once", () => {
    expect(needsFirstProfile(found, [], false)).toBe(true);
    expect(needsFirstProfile(found, [{ ...profile, gameId: "kh-coded" }], false)).toBe(true);
    expect(needsFirstProfile([], [], false)).toBe(false);
    expect(needsFirstProfile(found, [profile], false)).toBe(false);
    expect(needsFirstProfile(found, [], true)).toBe(false);
  });
});
