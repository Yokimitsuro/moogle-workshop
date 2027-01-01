import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { setLocalePreference } from "../../i18n";
import { RepositoryModSummary } from "./RepositoryModSummary";
import type { RepositoryReview } from "../../types";

const preview = "data:image/png;base64,cHJldmlldw==";
const review: RepositoryReview = {
  token: "review-1", title: "Example mod", author: "Example author",
  description: "Changes the menu colours.", icon: null, previews: [preview],
  declaredGame: "kh1", detectedGame: "kh1-final-mix", otherGames: [], commit: "a".repeat(40),
  isCollection: false, supportedGames: [], importableGames: [], disabledOptionalAssets: 0,
  files: [], scripts: [], scriptsTruncated: false, warnings: [], dependencies: [], canImport: true, downloadSize: 0, options: [],
  seed: null,
};
describe("repository confirmation summary", () => {
  it("shows the name, author, description and separate preview before import", () => {
    const html = renderToStaticMarkup(<RepositoryModSummary options={[]} review={review} />);
    expect(html).toContain("Example mod");
    expect(html).toContain("Example author");
    expect(html).toContain("Changes the menu colours.");
    expect(html).toContain(preview);
    expect(html.match(/<img /g)).toHaveLength(1); // No preview-as-icon fallback.
  });
  it("says how much is downloaded when it is added", () => {
    setLocalePreference("en");
    expect(renderToStaticMarkup(<RepositoryModSummary options={[]} review={review} />)).not.toContain("Download:");
    const large = renderToStaticMarkup(<RepositoryModSummary options={[]} review={{ ...review, downloadSize: 7_400_000_000 }} />);
    expect(large).toContain("Download: 7,400 MB");
  });
  it("keeps author content as text, not active markup", () => {
    const html = renderToStaticMarkup(<RepositoryModSummary options={[]} review={{ ...review, description: "<script>attack()</script>" }} />);
    expect(html).toContain("&lt;script&gt;");
    expect(html).not.toContain("<script>");
  });
  it("does not add an empty preview area and offers controls for multiple images", () => {
    const empty = renderToStaticMarkup(<RepositoryModSummary options={[]} review={{ ...review, description: null, author: null, previews: [] }} />);
    expect(empty).not.toContain("<figure");
    const multiple = renderToStaticMarkup(<RepositoryModSummary options={[]} review={{ ...review, previews: [preview, preview] }} />);
    expect(multiple).toContain("1 / 2");
    expect(multiple.match(/<button /g)).toHaveLength(2);
  });
  it("lists every dependency and its exact public repository before confirmation", () => {
    const dependencies = [
      { name: "owner/first", url: "https://github.com/owner/first", isInstalled: true },
      { name: "owner/second", url: "https://github.com/owner/second", isInstalled: false },
    ];
    const html = renderToStaticMarkup(<RepositoryModSummary options={[]} review={{ ...review, dependencies }} />);
    expect(html).toContain("owner/first");
    expect(html).toContain("https://github.com/owner/first");
    expect(html).toContain("owner/second");
    expect(html).toContain("https://github.com/owner/second");
    expect(html.match(/Already added/g)).toHaveLength(1);
  });
});
