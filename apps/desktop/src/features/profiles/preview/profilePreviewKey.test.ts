import { describe, expect, it } from "vitest";
import { profilePreviewKey } from "./profilePreviewKey";
import type { ModSummary, ProfileSummary } from "../../../types";

const profile: ProfileSummary = { id: "kh1-profile", name: "My profile", gameId: "kh1-final-mix",
  productId: "kh-1.5-2.5", edition: "pc-hd-1.5-2.5", mods: [
    { id: "mod.a", version: "1.0.0", name: "A", variantId: "kh1", enabled: true, priority: 0 },
    { id: "mod.b", version: "1.0.0", name: "B", variantId: "kh1", enabled: true, priority: 1 },
  ] };
const packages: ModSummary[] = [{ id: "mod.a", version: "1.0.0", name: "A", authors: ["Author"], path: "C:/a.khmod", variants: [] }];

describe("profile-bound previews", () => {
  const key = profilePreviewKey(profile, packages);
  it("separates profiles even if their names and selections are identical", () => {
    expect(profilePreviewKey({ ...profile, id: "another-profile" }, packages)).not.toBe(key);
    expect(profilePreviewKey({ ...profile, gameId: "kh2-final-mix" }, packages)).not.toBe(key);
  });
  it("invalidates changes to selection, priority, version and package location", () => {
    expect(profilePreviewKey({ ...profile, mods: [...profile.mods].reverse() }, packages)).not.toBe(key);
    for (const update of [{ enabled: false }, { priority: 2 }, { version: "2.0.0" }, { variantId: "other" }]) {
      expect(profilePreviewKey({ ...profile, mods: [{ ...profile.mods[0], ...update }, profile.mods[1]] }, packages)).not.toBe(key);
    }
    expect(profilePreviewKey({
      ...profile,
      mods: [{
        ...profile.mods[0],
        options: [{ id: "extra", name: "Extra", operationCount: 1, enabled: true }],
      }, profile.mods[1]],
    }, packages)).not.toBe(key);
    expect(profilePreviewKey(profile, [{ ...packages[0], path: "C:/reimported.khmod" }])).not.toBe(key);
    expect(profilePreviewKey(profile, [])).not.toBe(key);
  });
  it("does not invalidate due to a rename or an unrelated imported package", () => {
    expect(profilePreviewKey({ ...profile, name: "Renamed" }, packages)).toBe(key);
    expect(profilePreviewKey(profile, [...packages, { ...packages[0], id: "unrelated" }])).toBe(key);
  });
});
