import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { KhMelonMixPanel } from "./KhMelonMixPanel";

describe("KHMelonMix settings panel", () => {
  it("offers standalone setup when a collection is unavailable", () => {
    const html = renderToStaticMarkup(<KhMelonMixPanel root={null} />);
    expect(html).toContain("KHMelonMix");
    expect(html).toContain("Sin colección");
    expect(html).toContain("Integrado en la colección");
    expect(html).toContain("disabled");
  });
});
