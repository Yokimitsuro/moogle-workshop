import { beforeEach, describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { BackgroundRestoration, LuaConsentReview, isExpectedCancellation,
  profilePreparationExitAction } from "./ProfilePlay";
import { setLocalePreference } from "./i18n";

const review = { status: "luaConsent" as const, key: "review-key", version: "v1.9.1-hook",
  panaceaVersion: null, installPanacea: false, scripts: ["example — scripts/example.lua"],
  plugins: [] as string[], replacementFiles: ["DBGHELP.dll", "LuaBackend.toml"], existingRuntime: false };
const render = (replacementFiles: string[], acknowledged = false) => renderToStaticMarkup(
  <LuaConsentReview luaConsent={{ ...review, replacementFiles }} acknowledged={acknowledged}
    setAcknowledged={() => { throw new Error("Rendering must not grant consent"); }} />,
);

describe("Lua replacement review", () => {
  beforeEach(() => setLocalePreference("en"));
  it("lists both originals and explains backup and shared configuration without preselecting consent", () => {
    const html = render(review.replacementFiles);
    expect(html).toContain("DBGHELP.dll");
    expect(html).toContain("LuaBackend.toml");
    expect(html).toContain("backed up before replacement");
    expect(html).toContain("shared by games in this collection");
    expect(html).toContain("recoverable backup");
    expect(html).not.toContain('checked=""');
    expect(render(review.replacementFiles, true)).toContain('checked=""');
  });

  it("explains reuse without claiming that another loader will be downloaded or replaced", () => {
    const html = renderToStaticMarkup(<LuaConsentReview
      luaConsent={{ ...review, existingRuntime: true, replacementFiles: ["LuaBackend.toml"] }}
      acknowledged={false} setAcknowledged={() => undefined} />);
    expect(html).toContain("compatible runtime already installed");
    expect(html).toContain("runtime DLLs will remain unchanged");
    expect(html).not.toContain("downloaded from its official repository");
    expect(html).not.toContain("DBGHELP.dll");
  });
  it("does not claim replacement when installing into a clean folder", () => {
    const html = render([]);
    expect(html).not.toContain("Existing loader detected");
    expect(html).toContain("authorize installing the runtime");
  });
  it("renders file labels as inert text", () => {
    expect(render(["<script>bad()</script>"])).toContain("&lt;script&gt;");
    expect(render(["<script>bad()</script>"])).not.toContain("<script>");
  });
  it("lists native plugins separately and requires the same explicit trust", () => {
    const html = renderToStaticMarkup(<LuaConsentReview
      luaConsent={{ ...review, scripts: [], plugins: ["example — dlls/example.dll"], existingRuntime: true, replacementFiles: ["panacea_settings.txt"] }}
      acknowledged={false} setAcknowledged={() => undefined} />);
    expect(html).toContain("Native profile files (1)");
    expect(html).toContain("dlls/example.dll");
    expect(html).toContain("external code");
    expect(html).not.toContain('checked=""');
  });
  it("explains the pinned Panacea installation and transaction before consent", () => {
    const html = renderToStaticMarkup(<LuaConsentReview
      luaConsent={{ ...review, panaceaVersion: "release2-1691", installPanacea: true,
        scripts: [], plugins: [], replacementFiles: [] }}
      acknowledged={false} setAcknowledged={() => undefined} />);
    expect(html).toContain("Panacea release2-1691 will be downloaded");
    expect(html).toContain("single recoverable transaction");
    expect(html).not.toContain('checked=""');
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
