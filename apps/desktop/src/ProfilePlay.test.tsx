import { beforeEach, describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { LuaConsentReview } from "./ProfilePlay";
import { setLocalePreference } from "./i18n";

const review = { status: "luaConsent" as const, key: "review-key", version: "v1.9.1-hook", scripts: ["example — scripts/example.lua"], replacementFiles: ["DBGHELP.dll", "LuaBackend.toml"] };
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
  it("does not claim replacement when installing into a clean folder", () => {
    const html = render([]);
    expect(html).not.toContain("Existing loader detected");
    expect(html).toContain("authorize installing the external runtime");
  });
  it("renders file labels as inert text", () => {
    expect(render(["<script>bad()</script>"])).toContain("&lt;script&gt;");
    expect(render(["<script>bad()</script>"])).not.toContain("<script>");
  });
});
