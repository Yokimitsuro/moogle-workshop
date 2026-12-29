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
  unchanged: 0,
  leftOut: [], repeated: [], unknown: [], runsCode: false, compared: "yes",
};

function view(draft: Partial<ModDraft>, more: Partial<ModCreator> = {}) {
  const creator: ModCreator = {
    draft: { ...emptyDraft, ...draft }, extraction: null, extracted: null, working: false, error: null, result: null,
    ready: true, chooseGame: nothing, chooseFolder: nothing, leaveFolder: nothing, openFolder: nothing,
    findChanges: nothing, chooseIcon: nothing, removeIcon: nothing, write: nothing,
    saveFile: nothing, saveFolder: nothing, addToLibrary: nothing, ...more,
  };
  return renderToStaticMarkup(<CreateModView creator={creator} products={[]} onShowMods={nothing} />);
}
const reviewed = (changes: Partial<ModFolderReview>) =>
  view({ game: "kh-coded", folder: "C:\\Ventus", review: { ...review, ...changes } });

const extraction: ModCreator["extraction"] = {
  size: { original: 9_600_000_000, remastered: 35_800_000_000 }, installed: true, withRemastered: true,
  setWithRemastered: nothing, extract: nothing,
};
const kh2 = { game: "kh2-final-mix", folder: "D:\\KINGDOM HEARTS II FINAL MIX" };

describe("the page to create a mod", () => {
  beforeEach(() => setLocalePreference("en"));

  it("asks for the game before the folder", () => {
    expect(view({})).toContain("Choose the game");
    expect(view({})).not.toContain("Choose folder");
    expect(view({ game: "kh3-remind" })).toContain("your .pak files");
    expect(view({ game: "kh2-final-mix" })).toContain("remastered");
    expect(view({ game: "kh2-final-mix" })).not.toContain("Save .khmod");
  });

  it("offers to extract the games that can be extracted", () => {
    const game = { game: "kh2-final-mix" };
    expect(view(game, { extraction })).toContain("Extract game");
    expect(view(game, { extraction })).toContain("I already have my files");
    expect(view(game, { extraction })).toContain("about 45 GB");
    const small = { ...extraction, withRemastered: false } as ModCreator["extraction"];
    expect(view(game, { extraction: small })).toContain("about 9.6 GB");
    expect(view({ game: "kh3-remind" })).not.toContain("Extract game");
  });

  it("does not extract a game that is not installed", () => {
    const missing = { ...extraction, installed: false } as ModCreator["extraction"];
    const html = view({ game: "kh2-final-mix" }, { extraction: missing });
    expect(html).toContain("the game must be installed");
    expect(html).toMatch(/disabled=""[^>]*>(?:<svg.*?<\/svg>)?Extract game/);
  });

  it("says what to do with the extracted files", () => {
    const html = view(kh2, { extraction, extracted: { folder: kh2.folder, files: 88_510, missing: 850 } });
    expect(html).toContain("Game extracted: 88,510 files.");
    expect(html).toContain("850 files of the game that we cannot extract yet");
    expect(html).toContain("change the files you want");
    expect(html).toContain("Find my changes");
    expect(html).toContain("Open folder");
    expect(html).not.toContain("Save .khmod");
  });

  it("only takes what was changed", () => {
    const nothingYet = view({ ...kh2, review: { ...review, files: [], unchanged: 900 } }, { extraction });
    expect(nothingYet).toContain("You have not changed any file yet.");
    expect(nothingYet).not.toContain("That folder has no files");
    const changed = view({ ...kh2, review: { ...review, unchanged: 900 } }, { extraction });
    expect(changed).toContain("Files of the mod: 2");
    expect(changed).toContain("are the same as in the game");
    expect(changed).toContain("Save .khmod");
  });

  it("says that all the files fit", () => {
    const html = reviewed({});
    expect(html).toContain("Files of the mod: 2 · 2.5 MB.");
    expect(html).toContain("They all fit the game.");
    expect(html).toContain("Save .khmod");
    expect(html).toContain("Create folder with mod.yml");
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
    const file = view({}, { result: { kind: "file", path: "D:\\Ventus 1.0.0.khmod" } });
    expect(file).toContain("D:\\Ventus 1.0.0.khmod");
    expect(file).not.toContain("Open folder");
    const folder = view({}, { result: { kind: "folder", path: "D:\\Ventus" } });
    expect(folder).toContain("D:\\Ventus");
    expect(folder).toContain("Open folder");
    expect(view({}, { error: "there is already a folder with the name of the mod" })).toContain("There is already a folder");
    expect(view({}, { error: "the new folder would be inside the files of the mod" })).toContain("outside the folder with your files");
    expect(view({}, { error: "the folder has several mods" })).toContain("Choose the folder of only one.");
    expect(view({}, { error: "'b.pak' is the same PAK as another one" })).toContain("b.pak is the same as another .pak");
  });
});
