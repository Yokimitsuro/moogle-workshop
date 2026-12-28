import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import { KhMelonMixPanel } from "./KhMelonMixPanel";

describe("KHMelonMix settings panel", () => {
  beforeEach(() => setLocalePreference("en"));

  it("offers standalone setup when a collection is unavailable", () => {
    const html = renderToStaticMarkup(<KhMelonMixPanel root={null} />);
    expect(html).toContain("KHMelonMix");
    expect(html).toContain("Without the collection");
    expect(html).toContain("Integrated with the collection");
    expect(html).toContain("disabled");
  });
});
