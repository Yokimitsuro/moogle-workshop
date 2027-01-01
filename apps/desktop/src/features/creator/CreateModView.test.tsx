import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import type { ModFolderReview } from "../../types";
import { CreateModView } from "./CreateModView";
import { emptyDraft, withRelease, type ModDraft } from "./modDraft";
import type { ModCreator } from "./useModCreator";

const nothing = () => undefined;
const review: ModFolderReview = {
  name: "Ventus", author: "Ana", description: null, icon: null, files: ["sd/A1.TXT", "sd/B1.TXT"], size: 2_500_000,
  unchanged: 0,
  leftOut: [], repeated: [], unknown: [], runsCode: false, compared: "yes", options: [],
  groups: {}, needs: [],
};
const option = {
  name: "Blue", folder: "C:\\Ventus\\options\\Blue", files: ["sd/A1.TXT"], size: 1_000_000,
  unchanged: 0, leftOut: [], repeated: [], unknown: [],
};

function view(draft: Partial<ModDraft>, more: Partial<ModCreator> = {}) {
  const creator: ModCreator = {
    draft: { ...emptyDraft, ...draft }, extraction: null, extracted: null, working: false, error: null, result: null,
    ready: true, chooseGame: nothing, chooseFolder: nothing, leaveFolder: nothing, openFolder: nothing,
    addOption: nothing, removeOption: nothing, removed: null, readRelease: nothing, setFileUse: nothing, findChanges: nothing, chooseIcon: nothing, removeIcon: nothing, write: nothing, choose: nothing,
    saveFile: nothing, saveFolder: nothing, addToLibrary: nothing, ...more,
  };
  return renderToStaticMarkup(<CreateModView creator={creator} products={[]} onShowMods={nothing} />);
}
const reviewed = (changes: Partial<ModFolderReview>) =>
  view({ game: "kh-coded", folder: "C:\\Ventus", review: { ...review, ...changes } });

const extraction: ModCreator["extraction"] = {
  info: { original: 9_600_000_000, remastered: 35_800_000_000, key: null }, installed: true, withRemastered: true,
  setWithRemastered: nothing, key: "", setKey: nothing, extract: nothing,
};
const kh2 = { game: "kh2-final-mix", folder: "D:\\KINGDOM HEARTS II FINAL MIX" };

describe("the page to create a mod", () => {
  beforeEach(() => setLocalePreference("en"));

  it("asks for the game before the folder", () => {
    expect(view({})).toContain("Choose the game");
    expect(view({})).not.toContain("Choose folder");
    expect(view({ game: "kh3-remind" })).toContain("the .pak files you already have");
    expect(view({ game: "kh-melody-of-memory" })).toContain("AssetBundles, Data, Japan");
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
    expect(view(game, { extraction })).not.toContain("Key");
    expect(view({ game: "kh-coded" })).not.toContain("Extract game");
  });

  it("asks for the key of the games that are encrypted", () => {
    const encrypted = (key: "aes" | "password", typed: string) => ({
      ...extraction, info: { original: null, remastered: null, key }, key: typed,
    }) as ModCreator["extraction"];
    const extract = /disabled=""[^>]*>(?:<svg.*?<\/svg>)?Extract game/;
    const html = view({ game: "kh3-remind" }, { extraction: encrypted("aes", " ") });
    expect(html).toContain("AES key of the game");
    expect(html).toContain("It is not saved.");
    expect(html).toContain("takes many GB");
    expect(html).not.toContain("HD images");
    expect(html).toMatch(extract);
    expect(view({ game: "kh3-remind" }, { extraction: encrypted("aes", "00") })).not.toMatch(extract);
    // Only the changes of Melody of Memory are encrypted again.
    const files = { folder: "D:\\Files" };
    expect(view({ game: "kh-melody-of-memory", ...files }, { extraction: encrypted("password", "") }))
      .toContain("Key of the game");
    expect(view({ game: "kh3-remind", ...files }, { extraction: encrypted("aes", "") })).not.toContain("AES key");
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

  it("shows the options and what they have", () => {
    expect(reviewed({})).toContain("Add option");
    expect(reviewed({})).not.toContain("in its folder");
    const html = reviewed({ options: [option, { ...option, name: "Green", files: [], size: 0 }] });
    expect(html).toContain("Files of the option: 1 · 1.0 MB.");
    expect(html).toContain("It has no files yet");
    expect(html).toContain("press “Read the folder”");
    expect(html).not.toContain("Several options change the same file");
    const twice = reviewed({ options: [option, { ...option, name: "Green", unknown: ["sd/A1.TXT"] }] });
    expect(twice).toContain("Several options change the same file");
    expect(twice).toContain("The game does not have any of these files.");
  });

  it("asks for the group of the options", () => {
    const options = [option, { ...option, name: "Green" }, { ...option, name: "Red", files: ["sd/C1.TXT"] }];
    const grouped = (groups: Record<string, string>) =>
      view({ game: "kh-coded", folder: "C:\\Ventus", review: { ...review, options }, groups });
    expect(reviewed({ options: [option] })).toContain("Group (optional)");
    expect(grouped({}).match(/Group \(optional\)/g)).toHaveLength(3);
    const html = grouped({ Blue: "Color", Green: "color ", Red: "Mask" });
    expect(html).toContain("One of these, or none: Blue, Green.");
    expect(html).toContain("It only has Red.");
    expect(html).not.toContain("Several options change the same file");
  });

  it("can remove an option, and says where its files are", () => {
    const draft = { game: "kh-coded", folder: "C:\\Ventus", review: { ...review, options: [option] } };
    expect(view(draft)).toContain('aria-label="Remove Blue"');
    expect(view(draft)).not.toContain("were not deleted");
    const removed = { name: "Red", folder: "C:\\Ventus\\.removed-options\\Red" };
    expect(view(draft, { removed })).toContain("“Red” was removed. Its files were not deleted");
  });

  it("offers the files of a release when they say where they go", () => {
    for (const game of ["kh-0.2-birth-by-sleep", "kh3-remind", "kh-melody-of-memory", "kh-358-2-days-port", "kh-coded"]) {
      expect(view({ game })).toContain("They are already in a Release");
    }
    expect(view({ game: "kh2-final-mix" }, { extraction })).not.toContain("They are already in a Release");
  });

  it("asks what each file of a release is for", () => {
    const files = [{ name: "Voices.pak", size: 1e9 }, { name: "Song_ES.zip", size: 4e8 }];
    const found = { repository: "aqua/voices", version: "V1.0", files, leftOut: ["Voices.part1.rar"] };
    const draft = withRelease({ ...emptyDraft, game: "kh3-remind" }, found);
    const html = view(draft);
    expect(html).toContain("aqua/voices");
    expect(html).toContain("These files have nothing for this game");
    expect(html).toContain("Voices.part1.rar");
    expect(html).not.toContain("Name that the player will see");
    expect(html).not.toContain("Save .khmod");
    expect(html).not.toContain("Version");
    expect(html).toContain("Create folder with mod.yml");
    const release = draft.release!;
    const uses = { ...release.uses, "Song_ES.zip": { kind: "optional" as const, option: "Song", group: "Opening" } };
    const optional = view({ ...draft, release: { ...release, uses } });
    expect(optional).toContain("Name that the player will see");
    expect(optional).toContain("It only has Song.");
    expect(optional).toContain("This is what players who add your mod will see");
    const nothingFound = view(withRelease({ ...emptyDraft, game: "kh-coded" }, { ...found, files: [] }));
    expect(nothingFound).toContain("That Release has nothing for this game.");
    expect(nothingFound).not.toContain("Create folder with mod.yml");
  });

  it("shows the other mods that it needs", () => {
    const html = view({ game: "kh-coded", folder: "C:\\Ventus", review, needs: ["aqua/rooms"] });
    expect(html).toContain('href="https://github.com/aqua/rooms"');
    expect(html).toContain("Remove aqua/rooms");
  });

  it("accepts a mod that only has options", () => {
    const html = reviewed({ files: [], size: 0, options: [option] });
    expect(html).toContain("The mod only has options");
    expect(html).toContain("Save .khmod");
    const empty = reviewed({ files: [], unchanged: 900, options: [{ ...option, files: [], size: 0 }] });
    expect(empty).toContain("You have not changed any file yet.");
    expect(empty).toContain("Add option");
    expect(empty).not.toContain("Save .khmod");
    expect(reviewed({ files: [], leftOut: ["notes.md"] })).not.toContain("Add option");
  });

  it("shows where the mod is, and explains the errors", () => {
    const file = view({}, { result: { kind: "file", path: "D:\\Ventus 1.0.0.khmod", hasRelease: false } });
    expect(file).toContain("D:\\Ventus 1.0.0.khmod");
    expect(file).not.toContain("Open folder");
    const folder = view({}, { result: { kind: "folder", path: "D:\\Ventus", hasRelease: false } });
    expect(folder).toContain("D:\\Ventus");
    expect(folder).toContain("Open folder");
    expect(folder).not.toContain("Create a Release");
    const large = view({}, { result: { kind: "folder", path: "D:\\Ventus", hasRelease: true } });
    expect(large).toContain("Upload what is in repository to your repository.");
    expect(large).toContain("Create a Release in that repository and add all the ZIP files from release");
    const published = view({}, { result: { kind: "folder", path: "D:\\Ventus", hasRelease: false, repository: "aqua/voices" } });
    expect(published).toContain("Upload what is in that folder to aqua/voices.");
    expect(view({}, { error: "there is already a folder with the name of the mod" })).toContain("There is already a folder");
    expect(view({}, { error: "the new folder would be inside the files of the mod" })).toContain("outside the folder with your files");
    expect(view({}, { error: "the name of the option 'a?' cannot be used" })).toContain("“a?” cannot be used");
    expect(view({}, { error: "the name of the group 'aa' is too long" })).toContain("“aa” is too long");
    expect(view({}, { error: "'a/b/c' is not a mod of GitHub" })).toContain("a/b/c is not a mod from GitHub.");
    expect(view({}, { error: "'a.pak' is too large for a release" })).toContain("a.pak is larger.");
    expect(view({}, { error: "this is not the key of the game" })).toContain("does not open the files of the game");
    expect(view({}, { error: "the files of the game need their key" })).toContain("“Prepare the files”");
    expect(view({}, { error: "the folder has several mods" })).toContain("Choose the folder of only one.");
    expect(view({}, { error: "'b.pak' is the same PAK as another one" })).toContain("b.pak is the same as another .pak");
  });
});
