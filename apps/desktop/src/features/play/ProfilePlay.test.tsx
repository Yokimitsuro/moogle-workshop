import { beforeEach, describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import type { CodeReview } from "../../api/play";
import { setLocalePreference } from "../../i18n";
import { BackgroundRestoration } from "./BackgroundRestoration";
import { CodeReviewPanel } from "./CodeReviewPanel";
import { isExpectedCancellation, profilePreparationExitAction } from "./ProfilePlay";

const review: CodeReview = { status: "luaConsent", key: "review-key", version: "v1.9.1-hook",
  panaceaVersion: null, installPanacea: false, loaderChanged: false, existingRuntime: false,
  mods: [{ name: "Example", changed: false, files: ["scripts/example.lua"] }],
  replacementFiles: ["DBGHELP.dll", "LuaBackend.toml"] };
const render = (changes: Partial<CodeReview> = {}, acknowledged = false) => renderToStaticMarkup(
  <CodeReviewPanel review={{ ...review, ...changes }} acknowledged={acknowledged}
    setAcknowledged={() => { throw new Error("Rendering must not grant consent"); }} />,
);
/** What is on screen before anybody opens the technical details. */
const visible = (html: string) => html.replace(/<details[\s\S]*?<\/details>/g, "");

describe("review of mods that run code", () => {
  beforeEach(() => setLocalePreference("en"));
  it("names the mods and keeps every file behind the technical details", () => {
    const html = render();
    expect(visible(html)).toContain("<strong>Example</strong>");
    expect(visible(html)).toContain("Only use mods you trust");
    for (const file of ["scripts/example.lua", "DBGHELP.dll", "LuaBackend.toml", "v1.9.1-hook"]) {
      expect(html).toContain(file);
      expect(visible(html)).not.toContain(file);
    }
    expect(html).not.toContain("<details open");
  });
  it("never preselects the approval", () => {
    expect(render()).not.toContain('checked=""');
    expect(render({}, true)).toContain('checked=""');
  });
  it("says what happens to a loader that is replaced, and only then", () => {
    expect(visible(render())).toContain("The loader you already have will be saved");
    expect(render({ replacementFiles: [] })).not.toContain("The loader you already have");
    const reused = render({ existingRuntime: true, replacementFiles: ["LuaBackend.toml"] });
    expect(reused).not.toContain("The loader you already have");
    expect(reused).not.toContain("downloaded");
    expect(reused).toContain("LuaBackend.toml");
  });
  it("marks only the mods that changed since the last approval", () => {
    expect(render()).not.toContain("New or changed");
    const html = render({ mods: [...review.mods,
      { name: "<b>Other</b>", changed: true, files: ["dlls/<i>other</i>.dll"] }] });
    expect(html.match(/New or changed/g)).toHaveLength(1);
    expect(html.indexOf("New or changed")).toBeGreaterThan(html.indexOf("&lt;b&gt;Other"));
    expect(html).toContain("dlls/&lt;i&gt;other");
    expect(render()).not.toContain("loader has changed");
    expect(visible(render({ loaderChanged: true }))).toContain("loader has changed");
  });
  it("renders file names as inert text", () => {
    const html = render({ replacementFiles: ["<script>bad()</script>"] });
    expect(html).toContain("&lt;script&gt;");
    expect(html).not.toContain("<script>");
  });
  it("announces downloads before they are approved", () => {
    expect(visible(render())).toContain("LuaBackend, the loader these mods use, will be downloaded");
    const panacea = { panaceaVersion: "release2-1691", installPanacea: true, replacementFiles: [] };
    const empty = render({ ...panacea, mods: [] });
    expect(visible(empty)).toContain("about 80 MB are downloaded");
    expect(visible(empty)).toContain("I want to install the mod loader.");
    expect(empty).toContain("Panacea release2-1691");
    expect(empty).not.toContain("LuaBackend");
    const plugin = render({ ...panacea, mods: [{ name: "Plugin", changed: false, files: ["dlls/a.dll"] }] });
    expect(plugin).toContain("Panacea release2-1691");
    expect(plugin).not.toContain("LuaBackend");
    expect(render(panacea)).toContain("Panacea release2-1691 · LuaBackend Hook v1.9.1-hook");
    const module = render({ ...panacea,
      mods: [{ name: "Module", changed: false, files: ["scripts/io_packages/Net.dll"] }] });
    expect(module).toContain("LuaBackend Hook v1.9.1-hook");
    expect(module).toContain("scripts/io_packages/Net.dll");
  });
});

describe("background cancellation", () => {
  beforeEach(() => setLocalePreference("en"));

  it("shows overall restoration progress without blocking the library", () => {
    const html = renderToStaticMarkup(<BackgroundRestoration gameName="KINGDOM HEARTS FINAL MIX"
      busy error={null} onClose={() => undefined}
      progress={{ operationId: "operation", phase: "restoring", completed: 25, total: 100,
        entry: 2, entries: 8, cancellable: false }} />);
    expect(html).toContain("Safe restoration continues in the background");
    expect(html).toContain("2/8 · 25%");
    expect(html).toContain("Keep the app open");
    expect(html).not.toContain(">Close<");
  });

  it("dismisses preparation instead of trying to interrupt a mandatory restoration", () => {
    expect(profilePreparationExitAction(null)).toBe("cancel");
    expect(profilePreparationExitAction({ operationId: "operation", phase: "checking",
      completed: 0, total: 0, entry: 0, entries: 0, cancellable: true })).toBe("cancel");
    expect(profilePreparationExitAction({ operationId: "operation", phase: "restoring",
      completed: 25, total: 100, entry: 2, entries: 8, cancellable: false })).toBe("background");
  });

  it("keeps a recovery failure visible after background work stops", () => {
    const html = renderToStaticMarkup(<BackgroundRestoration gameName="KINGDOM HEARTS FINAL MIX"
      busy={false} error="Backup verification failed" progress={null} onClose={() => undefined} />);
    expect(html).toContain("Restoration needs attention");
    expect(html).toContain("Backup verification failed");
    expect(html).toContain("Recovery in Settings");
    expect(html).toContain(">Close<");
  });

  it("only treats explicit cancellation results as expected", () => {
    expect(isExpectedCancellation("Preparation cancelled; the game was not started.")).toBe(true);
    expect(isExpectedCancellation("installation operation canceled safely")).toBe(true);
    expect(isExpectedCancellation("Original file verification failed")).toBe(false);
  });
});
