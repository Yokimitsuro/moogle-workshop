import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { setLocalePreference } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import type { InstalledTool, ListedRepository, ToolDetails } from "../../types";
import { ToolCard } from "./ToolCard";
import { defaultToolFilters, filterTools, mergeTools, ownedTools } from "./toolList";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const listed = (repository: string, extra: Partial<ListedRepository> = {}): ListedRepository => ({
  repository, description: null, games: ["kh-birth-by-sleep-final-mix"], stars: 2, updatedAt: "2026-12-01T00:00:00Z", ...extra,
});
const installed = (repository: string, extra: Partial<InstalledTool> = {}): InstalledTool => ({
  repository, version: "v1.2", title: "Model Editor", description: "Opens models",
  games: ["kh-birth-by-sleep-final-mix"], icon: null, opens: true, ...extra,
});
const editor = listed("Aqua/BBS-Editor");
const viewer = listed("Terra/Viewer", { games: ["kh1-final-mix"], stars: 9 });
const names = (tools: ListedRepository[]) => tools.map((tool) => tool.repository);

describe("the list of tools", () => {
  const tools = mergeTools([editor, viewer], [installed("aqua/bbs-editor"), installed("Ven/Gone", { title: "Old Tool" })]);
  const filter = (extra: object, favorites: string[] = []) =>
    names(filterTools(tools, { ...defaultToolFilters, ...extra }, (key) => favorites.includes(key)));

  it("also has the installed ones that are not published any more", () => {
    expect(names(tools)).toEqual(["Aqua/BBS-Editor", "Terra/Viewer", "Ven/Gone"]);
    expect(mergeTools([], [installed("Ven/Gone")])).toHaveLength(1);
  });
  it("shows all, the installed or the others", () => {
    expect(filter({}).sort()).toEqual(["Aqua/BBS-Editor", "Terra/Viewer", "Ven/Gone"]);
    expect(filter({ owned: "installed" })).toEqual(["Aqua/BBS-Editor", "Ven/Gone"]);
    expect(filter({ owned: "missing" })).toEqual(["Terra/Viewer"]);
    expect(filter({ owned: "favorites" }, ["terra/viewer"])).toEqual(["Terra/Viewer"]);
    expect(filter({ owned: "favorites" })).toEqual([]);
    expect(ownedTools(tools, { owned: "installed" }, () => false)).toHaveLength(2);
    expect(filter({ owned: "installed", game: "kh1-final-mix" })).toEqual([]);
  });
  it("has the favorites first, and then the installed ones", () => {
    expect(filter({ order: "popular" })).toEqual(["Aqua/BBS-Editor", "Ven/Gone", "Terra/Viewer"]);
    expect(filter({}, ["terra/viewer"])).toEqual(["Terra/Viewer", "Aqua/BBS-Editor", "Ven/Gone"]);
    expect(filter({}, ["terra/viewer", "ven/gone"])).toEqual(["Ven/Gone", "Terra/Viewer", "Aqua/BBS-Editor"]);
  });
  it("finds a tool by the name of its repository or its own", () => {
    expect(filter({ query: "bbs editor" })).toEqual(["Aqua/BBS-Editor"]);
    expect(filter({ query: "old tool" })).toEqual(["Ven/Gone"]);
  });
});

describe("the card of a tool", () => {
  beforeEach(() => setLocalePreference("en"));
  const none = () => undefined;
  const details = (extra: Partial<ToolDetails> = {}): ToolDetails => ({
    icon: null, title: "BBS Model Editor", description: null, availability: "installable", problem: null, ...extra,
  });
  const card = (own: InstalledTool | null, found: ToolDetails | null, extra = {}) => renderToStaticMarkup(
    <ToolCard tool={{ ...editor, installed: own }} details={found} outdated={false} working={false} busy={false}
      onInstall={none} onUpdate={none} onRemove={none} onOpen={none} onOpenFolder={none} onOpenPage={none} {...extra} />);

  it("offers to install the ones with a tool.yml", () => {
    expect(card(null, details())).toContain("Install BBS Model Editor");
    expect(card(null, details())).not.toContain("disabled");
    expect(card(null, null)).toContain("disabled");
    expect(card(null, details(), { busy: true })).toContain("disabled");
  });
  it("only links to the others, and says why", () => {
    for (const [availability, reason] of [
      ["page", "following the instructions on its page"], ["otherSystem", "not available for your system"],
      ["damaged", "tool.yml has an error"],
    ] as const) {
      const html = card(null, details({ availability, problem: "missing field" }));
      expect(html).toContain(reason);
      expect(html).toContain("View on GitHub");
      expect(html).not.toContain("Install BBS");
    }
  });
  it("opens, updates and deletes the installed ones, also without internet", () => {
    const html = card(installed(editor.repository), null);
    for (const text of ["Open Model Editor", "Installed", "Version 1.2", "Uninstall Model Editor", "Open the folder of Model Editor"]) {
      expect(html).toContain(text);
    }
    expect(html).not.toContain("Update Model Editor");
    expect(card(installed(editor.repository), null, { outdated: true })).toContain("Update Model Editor");
  });
  it("explains in plain words what went wrong", () => {
    expect(explainError("close the tool 'Model Editor' first")).toBe("Close Model Editor and try again.");
    expect(explainError("invalid tool.yml: windows: missing field `download` at line 3")).toContain("missing field");
    expect(explainError("the last version of this tool has no file 'Editor-*.zip'")).toContain("Editor-*.zip is missing");
    expect(explainError("the last version of this tool has several files 'Editor-*.zip'")).toContain("several files");
    expect(explainError("not enough free space for this tool")).toContain("space");
  });
});
