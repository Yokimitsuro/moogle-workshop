import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { CatalogCard } from "./CatalogCard";
import { setLocalePreference } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const mod = {
  repository: "Fotia/KH1PC-French-Voices", description: "French <b>voices</b>", games: ["kh1-final-mix"],
  stars: 2, updatedAt: "2026-12-04T20:27:23Z", packageId: "external.github.com.fotia.kh1pc-french-voices", linkOnly: false,
};
const card = (extra: Partial<Parameters<typeof CatalogCard>[0]> = {}) => renderToStaticMarkup(
  <CatalogCard mod={mod} details={{ icon: null, importable: true }} owned={false} busy={false} onAdd={() => undefined} onOpen={() => undefined} {...extra} />);

describe("catalog card", () => {
  beforeEach(() => setLocalePreference("en"));
  it("shows what the mod is and lets the player add it", () => {
    const html = card();
    for (const text of ["KH1PC French Voices", "Fotia", "KINGDOM HEARTS FINAL MIX", "Dec 4, 2026", "Add KH1PC French Voices"]) {
      expect(html).toContain(text);
    }
    expect(html).toContain("French &lt;b&gt;voices&lt;/b&gt;");
  });
  it("does not offer a mod the player already has, or two imports at once", () => {
    expect(card({ owned: true })).toContain("Already added");
    expect(card({ owned: true })).not.toContain("Add KH1PC");
    expect(card({ busy: true })).toContain("disabled");
  });
  it("only links to a mod that cannot be added from here", () => {
    for (const html of [card({ details: { icon: null, importable: false } }), card({ details: null, mod: { ...mod, linkOnly: true } })]) {
      expect(html).toContain("following the instructions on its page");
      expect(html).toContain("View on GitHub");
      expect(html).not.toContain("Add KH1PC");
      expect(html).not.toContain("disabled");
    }
    expect(card()).not.toContain("instructions on its page");
  });
  it("waits to know whether a mod can be added", () => {
    expect(card()).not.toContain("disabled");
    expect(card({ details: null })).toContain("disabled");
  });
  it("explains why GitHub did not answer", () => {
    expect(explainError("GitHub search limit reached")).toContain("Wait a minute");
    expect(explainError("GitHub could not be reached: dns error")).toContain("internet connection");
    expect(explainError("GitHub answered with an error: 503 Service Unavailable")).toContain("trouble");
  });
});
