import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import type { ClientUpdate } from "../updates/useClientUpdate";
import { UpdatePanel } from "./UpdatePanel";

const state: ClientUpdate = {
  available: null, progress: null, updating: false, error: null, currentVersion: "0.1.27",
  checking: false, notice: null, check: async () => undefined, install: async () => undefined,
};
const render = (changes: Partial<ClientUpdate> = {}) =>
  renderToStaticMarkup(<UpdatePanel update={{ ...state, ...changes }} onShowNews={() => undefined} />);

describe("the version of the application, in Settings", () => {
  beforeEach(() => setLocalePreference("en"));

  it("shows the version and a button to look for a new one", () => {
    const html = render();
    expect(html).toContain("Moogle Workshop 0.1.27");
    expect(html).toContain("Check for updates");
    expect(render({ checking: true })).toContain('disabled=""');
    expect(render({ notice: "You have the latest version." })).toContain("You have the latest version.");
  });

  it("installs the new version from the same place", () => {
    const available = { currentVersion: "0.1.27", version: "0.1.28", notes: null, date: null };
    const html = render({ available });
    expect(html).toContain("0.1.28");
    expect(html).toContain("Update now");
    expect(html).not.toContain("Check for updates");
    expect(render({ available, updating: true })).toContain('disabled=""');
  });
});
