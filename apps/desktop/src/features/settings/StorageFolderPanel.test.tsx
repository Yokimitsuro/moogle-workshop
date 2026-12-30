import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import type { StoredThings } from "../../api/storageFolders";
import { setLocalePreference } from "../../i18n";
import { StorageFolderView } from "./StorageFolderPanel";

const nothing = () => undefined;
const view = (chosen: boolean, error: string | null = null, things: StoredThings = "mods", moved = false) =>
  renderToStaticMarkup(<StorageFolderView things={things}
    folder={{ folder: "D:\\Mods", chosen, size: 912_600_000 }} busy={false} moved={moved} error={error}
    onOpen={nothing} onReset={nothing} onChange={nothing} />);

describe("the folders of the mods and the tools", () => {
  beforeEach(() => setLocalePreference("en"));

  it("shows where they are and how much they take", () => {
    expect(view(false)).toContain("D:\\Mods");
    expect(view(false)).toContain("913 MB");
  });

  it("offers the usual folder only when another one is in use", () => {
    expect(view(false)).not.toContain("Go back to the usual folder");
    expect(view(true)).toContain("Go back to the usual folder");
  });

  it("says which of the two it is", () => {
    expect(view(true, null, "mods", true)).toContain("Your mods are now in this folder");
    const tools = view(true, null, "tools", true);
    expect(tools).toContain("Tools folder");
    expect(tools).toContain("Your tools are now in this folder");
    expect(tools).not.toContain("mods");
  });

  it("explains the problems", () => {
    expect(view(true, "There is not enough free space in this folder.")).toContain("There is not enough space in that folder.");
    expect(view(true, "The mods folder is missing: E:\\Mods")).toContain("cannot be found: E:\\Mods");
    expect(view(true, "The tools folder is missing: E:\\Tools")).toContain("cannot be found: E:\\Tools");
    expect(view(true, "This folder cannot be used.")).toContain("Choose another one.");
    expect(view(true, "this folder already has the tool 'Editor'")).toContain("already has Editor");
    expect(view(true, "close the tool 'Editor' first")).toContain("Close Editor");
  });
});
