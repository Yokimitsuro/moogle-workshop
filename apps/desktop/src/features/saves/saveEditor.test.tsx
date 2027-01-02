import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import type { FoundSaves, SaveField, SaveFile, SaveSection, SaveSlot } from "../../types";
import { CopyDialog } from "./CopyDialog";
import { EditPanel } from "./EditPanel";
import { ImportDialog } from "./ImportDialog";
import { SaveEditorView } from "./SaveEditorView";
import { fill, findMistake, readChanges, stillChanged, withValue } from "./saveDraft";
import { allSources, fileNameOf, isForGame, isOfOtherVersion, slotDetails, slotsToReplace, slotTitle } from "./saveSources";
import type { SaveEditor } from "./useSaveEditor";

const slot = (name: string, values: Partial<SaveSlot> = {}): SaveSlot => ({
  name, number: Number(name.slice(-2)), game: "kh2-final-mix", kind: "kh2", problem: null, modified: null, mark: "1",
  summary: { level: 12, munny: 3400, seconds: 3660, place: "Agrabah", day: null, character: null }, ...values,
});
const file = (path: string, slots: SaveSlot[], values: Partial<SaveFile> = {}): SaveFile =>
  ({ path, game: null, slots, newSlot: null, readOnly: false, canUndo: false, ...values });
const found = (path: string, slots: SaveSlot[], values: Partial<FoundSaves> = {}): FoundSaves =>
  ({ game: "kh2-final-mix", store: "steam", account: "1", profile: null, file: file(path, slots, { game: values.game ?? "kh2-final-mix" }), ...values });

const opened = (path: string, slots: SaveSlot[] = [], values: Partial<SaveFile> = {}) =>
  ({ from: path, file: file(path, slots, values) });

const field = (id: string, values: Partial<SaveField> = {}): SaveField =>
  ({ id, label: "count", name: null, value: 5, min: 0, max: 99, choices: [], ...values });
const sections: SaveSection[] = [
  { id: "general", name: null, fields: [
    field("munny", { label: "munny", max: 999_999 }),
    field("difficulty", { label: "difficulty", value: 2, max: 3, choices: [{ value: 1, label: "standard" }, { value: 2, label: "proud" }] }),
  ] },
  { id: "summons", name: null, fields: [field("genie", { label: "owned", name: "Genie", value: 0, max: 1 })] },
  { id: "recovery", name: null, fields: [field("potion", { name: "Potion" }), field("ether", { name: "Ether", value: 99 })] },
  { id: "keyblades", name: null, fields: [field("oblivion", { name: "Oblivion", value: 0 }), field("key", { name: "Kingdom Key", value: 2 })] },
];

const nothing = () => undefined;
const editor = (values: Partial<SaveEditor>): SaveEditor => ({
  sources: [], selected: null, problems: [], editing: null, busy: false, error: null, notice: null,
  look: async () => true, open: async () => [], clearError: nothing, select: nothing, close: nothing,
  edit: async () => true, setDraft: nothing, stopEditing: nothing, saveChanges: async () => true,
  copy: async () => true, exportSlot: async () => true, undo: async () => true, ...values,
});

describe("the save editor", () => {
  beforeEach(() => setLocalePreference("en"));

  it("only sends what changed, and nothing that the game cannot have", () => {
    const [munny, difficulty] = sections[0]!.fields as [SaveField, SaveField];
    let draft = withValue(munny, {}, "500");
    draft = withValue(difficulty, draft, "1");
    expect(readChanges(sections, draft)).toEqual({ munny: 500, difficulty: 1 });
    expect(readChanges(sections, withValue(munny, draft, "5"))).toEqual({ difficulty: 1 });
    for (const text of ["", "-1", "1000000", "1.5", "abc"]) {
      expect(findMistake(sections, withValue(munny, {}, text))?.id, text).toBe("munny");
    }
    expect(findMistake(sections, draft)).toBeUndefined();
  });

  it("keeps what was typed when the game saves in between", () => {
    const now: SaveSection[] = [{ id: "general", name: null, fields: [
      field("munny", { label: "munny", value: 900, max: 999_999 }), field("potion", { name: "Potion", value: 7 }),
    ] }];
    expect(stillChanged(now, { munny: "500", potion: "7", gone: "1", ether: "" })).toEqual({ munny: "500" });
  });

  it("says which number is not valid, because it can be out of sight", () => {
    const shown = renderToStaticMarkup(<EditPanel busy={false} error={null} onDraft={nothing} onSave={nothing} onClose={nothing}
      editing={{ path: "a", slot: slot("01"), sections, draft: { potion: "150" } }} />);
    expect(shown).toContain("Check Potion: From 0 to 99");
    expect(shown).not.toContain("Unsaved changes");
  });

  it("fills a whole section at once", () => {
    expect(fill(sections[1]!, {})).toEqual({ genie: "1" });
    expect(fill(sections[2]!, {})).toEqual({ potion: "99" });
    // The ones that the player has stay.
    expect(fill(sections[3]!, {})).toEqual({ oblivion: "1" });
  });

  it("names each file by its game, and says the account only when there are two", () => {
    const one = found("a", []);
    const other = found("b", [], { account: "2" });
    const titles = (...saves: FoundSaves[]) =>
      allSources({ saves, problems: [] }, [opened("D:\\PS3\\SAVE"), opened("a")]).map(({ title }) => title);
    expect(titles(one)).toEqual(["KH II · Steam", "SAVE"]);
    expect(titles(one, other)).toEqual(["KH II · Steam · 1", "KH II · Steam · 2", "SAVE", ]);
    expect(titles(one, { ...other, profile: "Seed" })).toEqual(["KH II · Steam", "KH II · Steam · Seed", "SAVE"]);
  });
  it("names the saves of the DS games by the program that plays them", () => {
    const emulator = found("roms", [], { game: "kh-358-2-days", store: "melonmix", account: "" });
    const port = found("saves", [], { game: "kh-358-2-days-port", store: "port", account: "1–3" });
    const more = { ...port, account: "4–99", file: file("slots", []) };
    const titles = (...saves: FoundSaves[]) => allSources({ saves, problems: [] }, []).map(({ title }) => title);
    expect(titles(emulator, { ...emulator, store: "steam" }, port))
      .toEqual(["Days · KHMelonMix", "Days · KHMelonMix · Steam", "Days PC"]);
    expect(titles({ ...emulator, profile: "Jared" }, port, more))
      .toEqual(["Days · KHMelonMix · Jared", "Days PC · Saves 1–3", "Days PC · Saves 4–99"]);
    const save = slot("DAYS-02", { kind: "days", summary: { ...slot("USR-00").summary, place: null, day: 357 } });
    expect(slotTitle(save)).toBe("Save 2 · Day 357");
    expect([save, slot("USR-02")].map(fileNameOf)).toEqual(["DAYS-02.sav", "USR-02"]);
  });
  it("names every game of the copy of a console", () => {
    const from = "D:\\copies\\My copy.zip";
    const inside = (name: string, game: string) => ({ from, file: file(`${from}\\KH\\${name}`, [], { game }) });
    const sources = allSources(null, [inside("KHFM.png", "kh1-final-mix"), inside("KHIIFM.png", "kh2-final-mix")]);
    expect(sources.map(({ title }) => title)).toEqual(["KH I · My copy.zip", "KH II · My copy.zip"]);
    // It does not need a save to take the place of.
    expect(sources.map((source) => isForGame(source.file, slot("USR-00")))).toEqual([false, true]);
  });
  it("says which save each one is", () => {
    expect(slotTitle(slot("USR-04"))).toBe("Save 4 · Agrabah");
    expect(slotDetails(slot("USR-04"), true)).toBe("KH II · Level 12 · 3,400 munny · 1 h 1 min");
    const alone = slot("PSP/SDDATA.BIN", { number: null, summary: { level: 1, munny: null, seconds: 0, place: null, day: null, character: "Aqua" } });
    expect(slotTitle(alone)).toBe("SDDATA.BIN");
    expect(slotDetails(alone, false)).toBe("Aqua · Level 1");
  });

  it("copies a save only to the same game", () => {
    const save = slot("USR-00");
    const console = opened("ps3", [slot("USR-01"), slot("USR-02", { problem: "damaged" }), slot("USR-03", { kind: "kh1" })]);
    expect(slotsToReplace(console.file, save).map(({ name }) => name)).toEqual(["USR-01"]);
    const [empty, other, card, photos] = allSources(
      { saves: [found("pc", []), found("kh1", [], { game: "kh1-final-mix" })], problems: [] },
      [console, opened("other", [slot("USR-01", { kind: "bbs" })])],
    );
    expect([empty, other, card, photos].map((source) => isForGame(source!.file, save))).toEqual([true, false, true, false]);
  });
  it("tells the first version of a game from its Final Mix", () => {
    const first = slot("BESLES-54235-00", { kind: "kh2-first" });
    expect(slotDetails(first, true)).toMatch(/^KH II \(original\) · /);
    const card = opened("card", [first]);
    const sources = allSources({ saves: [found("pc", [slot("USR-00")])], problems: [] }, [card]);
    expect(sources.map((source) => isForGame(source.file, first))).toEqual([false, true]);
    expect(isForGame(card.file, slot("USR-00"))).toBe(false);
    expect(isOfOtherVersion(card.file, slot("USR-00"))).toBe(true);
    expect(isOfOtherVersion(card.file, first)).toBe(false);
    // Kingdom Hearts III is the only one that can go from one version to another.
    const ofKh3 = (name: string, kind: "kh3" | "kh3-ps4") => slot(name, { kind, game: "kh3-remind" });
    const [computer, console] = [ofKh3("KHIII_slot01", "kh3"), ofKh3("slot00", "kh3-ps4")];
    expect(slotsToReplace(file("pc", [computer]), console)).toEqual([computer]);
    expect(slotsToReplace(file("ps4", [console]), computer)).toEqual([console]);
    expect(isOfOtherVersion(file("pc", [computer]), console)).toBe(false);
  });
  it("names the saves of Game Boy Advance, that always go together", () => {
    const sora = slot("SORA-01", { kind: "com", game: "kh-chain-of-memories", summary: { ...slot("USR-00").summary, munny: null, character: "Sora" } });
    expect(slotDetails(sora, true)).toBe("CoM · Sora · Level 12 · 1 h 1 min");
    expect(fileNameOf(sora)).toBe("khcom.sav");
    expect(fileNameOf({ ...sora, kind: "kh3", name: "data/slot1.z" })).toBe("slot1.bin");
  });
  it("names the saves that have no number, and the ones of the game itself", () => {
    const summary = { ...slot("USR-00").summary, place: null };
    expect(slotTitle(slot("KH0.2-00", { kind: "kh02", summary }))).toBe("Autosave");
    expect(slotTitle(slot("KH0.2-01", { kind: "kh02", summary }))).toBe("Save 1");
    expect(slotTitle(slot("backup.inf", { kind: "melody", number: null, summary }))).toBe("Your save");
    expect(slotTitle(slot("XB1-BBS-??", { kind: "bbs", number: null, summary }))).toBe("Save without a number");
  });
  it("shows the hour that the game wrote, wherever the player is", () => {
    const modified = Date.UTC(2023, 5, 1, 23, 30) / 1000;
    expect(slotDetails(slot("KH0.2-01", { kind: "kh02", modified }), false)).toMatch(/Jun 1, 2023.*11:30/);
  });
  it("asks where a save goes", () => {
    const save = slot("USR-00");
    const sources = allSources({ saves: [
      { ...found("pc", [save, slot("USR-01")]), file: file("pc", [save, slot("USR-01")], { game: "kh2-final-mix", newSlot: "kh2" }) },
      found("epic", [], { store: "epic" }),
    ], problems: [] }, [opened("save.psv", [save], { readOnly: true })]);
    const html = renderToStaticMarkup(
      <CopyDialog slot={save} from={sources[0]!} saves={editor({ sources })} onClose={nothing} />);
    expect(html).toContain("KH II · Steam");
    expect(html).toContain("Save once in that game first");
    expect(html).toContain("Saves can only be taken out of here");
    // Nothing is chosen yet, so nothing can be copied.
    expect(html).not.toContain("In which slot?");
    expect(html).toMatch(/class="primary-button" disabled=""/);
  });

  describe("when a save is imported", () => {
    const sent = (...slots: SaveSlot[]) => opened("D:\\sent\\USR-07", slots);
    const own = (store: FoundSaves["store"], values: Partial<SaveFile> = {}) => ({
      ...found(store, [slot("USR-03")], { store }),
      file: file(store, [slot("USR-03")], { game: "kh2-final-mix", newSlot: "kh2", ...values }),
    });
    const show = (saves: FoundSaves[], ...slots: SaveSlot[]) => {
      const sources = allSources({ saves, problems: [] }, [sent(...slots)]);
      return renderToStaticMarkup(
        <ImportDialog paths={["D:\\sent\\USR-07"]} saves={editor({ sources })} onClose={nothing} />);
    };

    it("goes to the game of the player without asking, when there is only one", () => {
      const html = show([own("steam"), found("kh1", [], { game: "kh1-final-mix" })], slot("USR-07"));
      expect(html).toContain("<strong>Agrabah</strong>KH II · Level 12");
      expect(html).toContain("It will go to KH II · Steam.");
      expect(html).not.toContain("Where to?");
      expect(html).toContain("In which slot?");
      // A free slot is the usual choice, so it is ready.
      expect(html).toMatch(/class="primary-button">.*Import<\/button>/);
      expect(html).not.toContain("Save to a file");
      expect(html).not.toContain("will be overwritten");
    });
    it("asks where when the game is in several places", () => {
      const html = show([own("steam"), own("epic")], slot("USR-07"));
      expect(html.match(/name="destination"/g)).toHaveLength(2);
      expect(html).toMatch(/class="primary-button" disabled=""/);
    });
    it("asks which one when the file has several", () => {
      const html = show([own("steam")], slot("USR-07"), slot("USR-08", { problem: "damaged" }));
      expect(html).toContain("Which save do you want to import?");
      expect(html.match(/>Choose</g)).toHaveLength(1);
      expect(html).toContain("This save is damaged.");
    });
    it("says what is missing when it cannot go to this PC", () => {
      expect(show([], slot("USR-07"))).toContain("We found no saves of this game on this PC.");
      expect(show([own("steam", { newSlot: null, slots: [] })], slot("USR-07"))).toContain("Save once in it and try again.");
      const first = slot("BESLES-54235-00", { kind: "kh2-first" });
      expect(show([own("steam")], first)).toContain("does not work in the one on this PC");
    });
  });

  it("shows every value, and the mistakes", () => {
    const html = renderToStaticMarkup(<EditPanel busy={false} error={null} onDraft={nothing} onSave={nothing} onClose={nothing}
      editing={{ path: "pc", slot: slot("USR-00"), sections, draft: { munny: "9999999", potion: "9" } }} />);
    expect(html).toContain("From 0 to 999999");
    expect(html).toContain("Check Munny: From 0 to 999999");
    expect(html).toContain('<option value="2" selected="">Proud</option>');
    expect(html).toContain("<span>Genie</span>");
    expect(html).toContain("One of each");
    expect(html).toMatch(/class="primary-button" disabled=""/);
  });
  it("explains the limits of a game", () => {
    const view = (kind: SaveSlot["kind"], all: SaveSection[], draft = {}) => renderToStaticMarkup(
      <EditPanel busy={false} error={null} onDraft={nothing} onSave={nothing} onClose={nothing}
        editing={{ path: "pc", slot: slot("USR-00", { kind }), sections: all, draft }} />);
    const levels: SaveSection = { id: "levels", name: null, fields: [
      field("up", { name: "Level Up", min: 40, value: 50 }), field("more", { name: "Slot Releaser", max: 105 }),
    ] };
    const days = view("days", [levels], { up: "3" });
    expect(days).toContain("From 40 to 99. In use: 40");
    expect(days).toContain("Everything at maximum");
    expect(days).toContain("Your level depends on the Level Up panels");
    const songs: SaveSection = { id: "materials", name: null, fields: [field("shard", { name: "Lucid Shard", max: 999 })] };
    const melody = view("melody", [songs]);
    expect(melody).toContain("999 of each");
    expect(melody).not.toContain("Key items");
    // The Keyblade that Sora has in his hand.
    const worn = field("key", { label: "owned", name: "Kingdom Key 3.0", value: 1, min: 1, max: 1 });
    expect(view("recoded", [{ id: "keyblade-versions", name: null, fields: [worn] }])).toMatch(/type="checkbox" disabled=""/);
  });
  it("chooses the game from a list", () => {
    const sources = allSources({ saves: [found("pc", [slot("USR-00")]), found("epic", [], { store: "epic" })], problems: [] },
      [opened("D:\\card.ps2", [slot("USR-00")])]);
    const view = (selected: number) => renderToStaticMarkup(
      <SaveEditorView saves={editor({ sources, selected: sources[selected]! })} />);
    expect(view(0)).toMatch(/<optgroup label="On this PC"><option value="pc" selected="">KH II · Steam \(1\)<\/option>/);
    expect(view(0)).toContain('<optgroup label="Opened files">');
    // Only what the player opened can be closed.
    expect(view(0)).not.toContain("Close KH II · card.ps2");
    expect(view(2)).toContain("Close KH II · card.ps2");
  });
  it("does not offer to change what can only be read", () => {
    const view = (shown: SaveFile) => {
      const sources = allSources(null, [{ from: shown.path, file: shown }]);
      return renderToStaticMarkup(<SaveEditorView saves={editor({ sources, selected: sources[0]! })} />);
    };
    expect(view(file("card.ps2", [slot("USR-00")]))).toContain("Edit Save 0");
    const readOnly = view(file("save.psv", [slot("USR-00")], { readOnly: true }));
    expect(readOnly).not.toContain("Edit Save 0");
    expect(readOnly).toContain("Copy Save 0");
    const damaged = view(file("card.ps2", [slot("USR-00", { problem: "damaged" })]));
    expect(damaged).toContain("This save is damaged.");
    expect(damaged).not.toContain("Copy Save 0");
  });

  it("only speaks of the saves of this computer next to them", () => {
    const sources = allSources({ saves: [found("pc", [slot("USR-00")])], problems: [] }, [opened("D:\\PS4\\kh3", [slot("slot0.bin")])]);
    const problems = ["these saves are locked with an account that is not in their folder"];
    const view = (own: boolean) => renderToStaticMarkup(<SaveEditorView
      saves={editor({ sources, problems, selected: sources.find((source) => !source.found !== own)! })} />);
    expect(view(true)).toContain("belong to an account");
    expect(view(false)).not.toContain("belong to an account");
  });

  it("has errors that a player understands", () => {
    const messages = [
      "the save cannot be used in C:\\a.png: Access is denied. (os error 5)", "there are no saves of these games in D:\\PS3",
      "this save is not there any more", "this save cannot be changed", "this kind of file can only be read",
      "'0.level' cannot have that value", "these saves are of different games or versions",
      "the game needs a save of its own first", "the saves of the Microsoft Store could not be read: C:\\a",
      "these saves are locked with an account that is not in their folder",
      "there is no free slot", "the save does not fit there",
      "there is nothing to undo", "the save changed after the last edit", "the copy of the save cannot be used: invalid Zip archive",
    ];
    for (const message of messages) expect(explainError(message)).not.toBe(message);
    expect(explainError(messages[0]!)).toContain("C:\\a.png");
    for (const file of ["copy.rar", "CUSA12031.zip"]) {
      expect(explainError(`there are no saves of these games in D:\\${file}`)).toContain("Unpack this file first");
    }
  });
});
