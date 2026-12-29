import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import type { ModFolderReview } from "../../types";
import { CreateModView } from "./CreateModView";
import { emptyDraft, type ModDraft } from "./modDraft";
import type { ModCreator } from "./useModCreator";

const nothing = () => undefined;
const review: ModFolderReview = {
  name: "Ventus", author: "Ana", description: null, icon: null, files: ["sd/A1.TXT", "sd/B1.TXT"], size: 2_500_000,
  leftOut: [], repeated: [], unknown: [], runsCode: false, compared: "yes",
};

function view(draft: Partial<ModDraft>, more: Partial<ModCreator> = {}) {
  const creator: ModCreator = {
    draft: { ...emptyDraft, ...draft }, working: false, error: null, result: null, ready: true,
    chooseGame: nothing, chooseFolder: nothing, chooseIcon: nothing, removeIcon: nothing, write: nothing,
    saveFile: nothing, addToLibrary: nothing, ...more,
  };
  return renderToStaticMarkup(<CreateModView creator={creator} products={[]} onBack={nothing} onShowMods={nothing} />);
}
const reviewed = (changes: Partial<ModFolderReview>) =>
  view({ game: "kh-coded", folder: "C:\\Ventus", review: { ...review, ...changes } });

describe("the page to create a mod", () => {
  beforeEach(() => setLocalePreference("en"));

  it("asks for the game before the folder", () => {
    expect(view({})).toContain("First choose the game");
    expect(view({})).not.toContain("Choose folder");
    expect(view({ game: "kh3-remind" })).toContain("your .pak files");
    expect(view({ game: "kh2-final-mix" })).toContain("remastered");
    expect(view({ game: "kh2-final-mix" })).not.toContain("Save .khmod");
  });

  it("says that all the files fit", () => {
    const html = reviewed({});
    expect(html).toContain("Files of the mod: 2 · 2.5 MB.");
    expect(html).toContain("They all fit the game.");
    expect(html).toContain("Save .khmod");
  });

  it("warns about what does not fit", () => {
    const html = reviewed({ unknown: ["sd/B1.TXT"], leftOut: ["notes.md"], repeated: ["SD/A1.TXT"], runsCode: true });
    expect(html).not.toContain("They all fit the game.");
    expect(html).toContain("The game does not have these files.");
    expect(html).toContain("The game does not use these files");
    expect(html).toContain("go to the same place");
    expect(html).toContain("scripts or programs");
    expect(reviewed({ unknown: review.files })).toContain("The game does not have any of these files.");
  });

  it("does not promise anything when the game could not be read", () => {
    expect(reviewed({ compared: "no" })).toContain("We could not read this game");
    expect(reviewed({ compared: "notNeeded" })).not.toContain("We could not read this game");
    expect(reviewed({ compared: "notNeeded" })).not.toContain("They all fit the game.");
  });

  it("does not offer to save a folder without files of the game", () => {
    const html = reviewed({ files: [], leftOut: ["notes.md"] });
    expect(html).toContain("That folder has no files for this game.");
    expect(html).not.toContain("Save .khmod");
  });

  it("shows where the mod is, and explains the errors", () => {
    expect(view({}, { result: { path: "D:\\Ventus 1.0.0.khmod" } })).toContain("D:\\Ventus 1.0.0.khmod");
    expect(view({}, { error: "the folder has several mods" })).toContain("Choose the folder of only one.");
    expect(view({}, { error: "'b.pak' is the same PAK as another one" })).toContain("b.pak is the same as another .pak");
  });
});
