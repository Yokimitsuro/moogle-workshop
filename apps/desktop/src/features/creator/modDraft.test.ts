import { describe, expect, it } from "vitest";
import type { ModFolderReview } from "../../types";
import { canCreate, emptyDraft, modFileName, repeatedInOptions, withOption, withReview } from "./modDraft";

const review: ModFolderReview = {
  name: "Ventus", author: null, description: null, icon: null, files: ["sd/A1.TXT"], size: 10, unchanged: 0,
  leftOut: [], repeated: [], unknown: [], runsCode: false, compared: "yes",
  options: [],
};
const option = {
  name: "Blue", folder: "C:\\Ventus\\options\\Blue", files: ["obj/a.bin"], size: 1, unchanged: 0, leftOut: [], repeated: [], unknown: [],
};
const icon = { path: "C:\\icon.png", image: "data:image/png;base64,AA==" };

describe("the mod that is being made", () => {
  it("takes its name from the folder until the player writes one", () => {
    const first = withReview({ ...emptyDraft, folder: "C:\\Ventus" }, review);
    expect(first.name).toBe("Ventus");
    const second = withReview(first, { ...review, name: "Cloud", author: "Eva" });
    expect(second).toMatchObject({ name: "Cloud", author: "Eva" });
    const written = withReview({ ...second, name: "My mod" }, { ...review, name: "Roxas", author: "Ana" });
    expect(written).toMatchObject({ name: "My mod", author: "Ana" });
  });

  it("keeps the icon that the player chose", () => {
    const first = withReview(emptyDraft, { ...review, icon });
    expect(first.icon).toEqual(icon);
    expect(withReview(first, review).icon).toBeNull();
    const chosen = { ...icon, path: "C:\\other.png" };
    expect(withReview({ ...first, icon: chosen }, review).icon).toEqual(chosen);
  });

  it("needs files, a name and an author", () => {
    const draft = { ...withReview({ ...emptyDraft, folder: "C:\\Ventus" }, review), author: "Ana" };
    expect(canCreate(draft)).toBe(true);
    expect(canCreate({ ...draft, author: " " })).toBe(false);
    expect(canCreate({ ...draft, review: { ...review, files: [] } })).toBe(false);
    expect(canCreate({ ...draft, folder: null })).toBe(false);
  });

  it("can have only options", () => {
    const draft = { ...withReview({ ...emptyDraft, folder: "C:\\Ventus" }, { ...review, files: [] }), author: "Ana" };
    expect(canCreate(withOption(draft, { ...option, files: [] }))).toBe(false);
    expect(canCreate(withOption(draft, option))).toBe(true);
  });

  it("adds each option once, in the order of their names", () => {
    const draft = withReview(emptyDraft, { ...review, options: [option] });
    const added = withOption(withOption(draft, { ...option, name: "Amber" }), { ...option, name: "blue", files: [] });
    expect(added.review?.options.map((each) => each.name)).toEqual(["Amber", "Blue"]);
    expect(withOption(emptyDraft, option)).toBe(emptyDraft);
    expect(repeatedInOptions(added.review?.options ?? [])).toBe(true);
    expect(repeatedInOptions([option])).toBe(false);
  });

  it("proposes a file name that Windows accepts", () => {
    expect(modFileName({ ...emptyDraft, name: "Ventus: 358/2?" })).toBe("Ventus- 358-2- 1.0.0.khmod");
  });
});
