import { describe, expect, it } from "vitest";
import type { ModFolderReview } from "../../types";
import {
  canCreate, emptyDraft, modFileName, optionGroups, repeatedInOptions, withFolder, withOption, withoutOption, withReview,
} from "./modDraft";

const review: ModFolderReview = {
  name: "Ventus", author: null, description: null, icon: null, files: ["sd/A1.TXT"], size: 10, unchanged: 0,
  leftOut: [], repeated: [], unknown: [], runsCode: false, compared: "yes",
  options: [], groups: {}, needs: [],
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
    expect(repeatedInOptions(added.review?.options ?? [], {})).toBe(true);
    expect(repeatedInOptions([option], {})).toBe(false);
  });

  it("forgets the option that is removed, and its group", () => {
    const red = { ...option, name: "Red" };
    const draft = { ...withReview(emptyDraft, { ...review, options: [option, red] }), groups: { Blue: "Color", Red: "Color" } };
    const left = withoutOption(draft, "Blue");
    expect(left.review?.options).toEqual([red]);
    expect(left.groups).toEqual({ Red: "Color" });
  });

  it("starts again with another folder, except for what the player wrote", () => {
    const first = withReview({ ...emptyDraft, folder: "C:\\A" }, {
      ...review, name: "Ventus", author: "Eva", icon, needs: ["a/b"], groups: { Blue: "Color" },
    });
    expect(first).toMatchObject({ needs: ["a/b"], groups: { Blue: "Color" } });
    expect(withFolder(first, "C:\\A")).toBe(first);
    expect(withFolder({ ...first, author: "Ana" }, "C:\\B")).toEqual({ ...emptyDraft, folder: "C:\\B", author: "Ana" });
    expect(withFolder({ ...first, needs: ["c/d"] }, "C:\\B").needs).toEqual(["c/d"]);
  });

  it("keeps the groups and the mods that the player chose", () => {
    const chosen = { ...emptyDraft, groups: { Blue: "" }, needs: ["c/d"] };
    const next = withReview(chosen, { ...review, groups: { Blue: "Color", Red: "Color" }, needs: ["a/b"] });
    expect(next).toMatchObject({ groups: { Blue: "", Red: "Color" }, needs: ["c/d"] });
  });

  it("knows which options exclude each other", () => {
    const [blue, red, voices] = ["Blue", "Red", "Voices"].map((name) => ({ ...option, name }));
    const groups = { Blue: "Color", Red: " color", Voices: " ", Old: "Color" };
    expect(optionGroups([blue, red, voices], groups)).toEqual([{ title: "Color", options: ["Blue", "Red"] }]);
    expect(repeatedInOptions([blue, red], groups)).toBe(false);
    expect(repeatedInOptions([blue, red, voices], groups)).toBe(true);
    expect(repeatedInOptions([blue, red], { Blue: "Color", Red: "Mask" })).toBe(true);
  });

  it("proposes a file name that Windows accepts", () => {
    expect(modFileName({ ...emptyDraft, name: "Ventus: 358/2?" })).toBe("Ventus- 358-2- 1.0.0.khmod");
  });
});
