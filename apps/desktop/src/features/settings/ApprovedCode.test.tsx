import { beforeEach, describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import type { ApprovedMods } from "../../api/play";
import { ApprovedCodePanel } from "./ApprovedCode";
import { setLocalePreference } from "../../i18n";

const render = (approved: ApprovedMods | null, error: string | null = null) => renderToStaticMarkup(
  <ApprovedCodePanel approved={approved} busy={false} error={error}
    onForget={() => { throw new Error("Rendering must not withdraw anything"); }} />);

describe("approved mods", () => {
  beforeEach(() => setLocalePreference("en"));
  it("keeps the names folded behind one line and offers to forget them", () => {
    const html = render({ mods: ["Re:Fined", "<b>Camera</b>"], loaderOnly: false });
    expect(html).toContain("<summary>Show mods (2)</summary>");
    expect(html).toContain("<details>");
    expect(html).toContain("<li>Re:Fined</li>");
    expect(html).toContain("&lt;b&gt;Camera");
    expect(html).toContain("Forget approvals");
  });
  it("shows no button or list when there is nothing to forget", () => {
    const html = render({ mods: [], loaderOnly: false });
    expect(html).toContain("have not approved any");
    expect(html).not.toContain("<button");
    expect(html).not.toContain("<details");
    expect(render(null)).not.toContain("<button");
    expect(render(null)).not.toContain('role="status"');
  });
  it("can also forget a loader that no mod with code uses", () => {
    const html = render({ mods: [], loaderOnly: true });
    expect(html).toContain("Only the mod loader is approved");
    expect(html).toContain("Forget approvals");
  });
  it("reports a failure", () => {
    expect(render({ mods: ["One"], loaderOnly: false }, "disk error")).toContain('role="alert"');
  });
});
