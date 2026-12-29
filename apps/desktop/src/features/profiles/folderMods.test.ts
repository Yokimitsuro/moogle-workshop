import { describe, expect, it } from "vitest";
import type { FolderMod, ProfileSummary } from "../../types";
import { allFolderMods, folderModsGame, folderModsIn, needsFirstProfile } from "./folderMods";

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
