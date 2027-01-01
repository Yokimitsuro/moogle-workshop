import { describe, expect, it } from "vitest";
import { canCreate, emptyDraft, withRelease } from "./modDraft";
import {
  firstOfPart, isReleaseReady, releaseDraft, releaseFiles, releaseOptions, releaseRepository, type FileUse,
} from "./releaseDraft";

const files = ["Voices.pak", "Opening_ES.zip", "Opening-FR.zip", "Ending.1.zip", "Ending.2.zip"]
  .map((name) => ({ name, size: 10 }));
const found = { repository: "Aqua/Voices", version: "v1", files, leftOut: [] };
const optional = (option: string, group = ""): FileUse => ({ kind: "optional", option, group });
const release = {
  ...releaseDraft(found, null),
  uses: {
    "Voices.pak": { kind: "always" as const, option: "Voices", group: "" },
    "Opening_ES.zip": optional(" In Spanish ", "Opening"),
    "Opening-FR.zip": optional("In French", "opening "),
    "Ending.1.zip": optional("Ending"),
    "Ending.2.zip": optional("ending", "Other"),
  },
};

describe("a mod with the files of a release", () => {
  it("finds the repository in any of its addresses", () => {
    for (const address of [
      "Aqua/Voices", "https://github.com/Aqua/Voices", "github.com/Aqua/Voices/", "https://github.com/Aqua/Voices.git",
      " https://www.github.com/Aqua/Voices/releases ", "https://github.com/Aqua/Voices/releases/tag/V1.0",
      "https://github.com/Aqua/Voices/releases/download/V1.0/Voices.pak",
    ]) expect(releaseRepository(address), address).toBe("Aqua/Voices");
    for (const address of ["", "Aqua", "https://github.com/Aqua", "https://example.com/Aqua/Voices", "https://example.com/github.com/a/b"]) {
      expect(releaseRepository(address), address).toBeNull();
    }
  });

  it("uses all the files until the author says something else", () => {
    const draft = releaseDraft(found, null);
    expect(releaseFiles(draft).every(({ option }) => option === null)).toBe(true);
    expect(draft.uses["Opening_ES.zip"].option).toBe("Opening ES");
    const again = releaseDraft({ ...found, files: [...files, { name: "New.zip", size: 1 }] }, release);
    expect(again.uses["Opening-FR.zip"]).toEqual(release.uses["Opening-FR.zip"]);
    expect(again.uses["New.zip"].kind).toBe("always");
    const other = releaseDraft({ ...found, repository: "Aqua/Other" }, release);
    expect(other.uses["Ending.1.zip"].kind).toBe("always");
  });

  it("puts together the files with the same name", () => {
    expect(releaseOptions(release)).toEqual([
      { id: "In Spanish", name: "In Spanish", size: 10, group: "Opening" },
      { id: "In French", name: "In French", size: 10, group: "Opening" },
      { id: "Ending", name: "Ending", size: 20, group: null },
    ]);
    expect(firstOfPart(release, "Ending.2.zip")).toBe("Ending.1.zip");
    expect(firstOfPart(release, "Ending.1.zip")).toBeNull();
    expect(releaseFiles(release).map(({ option }) => option)).toEqual([null, "In Spanish", "In French", "Ending", "Ending"]);
  });

  it("needs a file, and a name for each optional one", () => {
    const withUse = (use: FileUse) => ({
      ...release, uses: Object.fromEntries(files.map(({ name }) => [name, use])),
    });
    expect(isReleaseReady(release)).toBe(true);
    expect(isReleaseReady(withUse(optional(" ")))).toBe(false);
    expect(isReleaseReady(withUse({ ...optional(""), kind: "unused" }))).toBe(false);
    expect(releaseFiles(withUse({ ...optional(""), kind: "unused" }))).toEqual([]);
    const draft = withRelease({ ...emptyDraft, game: "kh3-remind", author: "Aqua" }, found);
    expect(draft.name).toBe("Voices");
    expect(canCreate(draft)).toBe(true);
    expect(canCreate({ ...draft, author: " " })).toBe(false);
    expect(withRelease({ ...draft, name: "Mine" }, found).name).toBe("Mine");
  });
});
