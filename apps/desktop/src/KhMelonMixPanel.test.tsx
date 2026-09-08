import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { KhMelonMixPanel } from "./KhMelonMixPanel";

describe("KHMelonMix settings panel", () => {
  it("explains the ROM boundary and disables installation without a collection", () => {
    const html = renderToStaticMarkup(<KhMelonMixPanel root={null} />);
    expect(html).toContain("KHMelonMix");
    expect(html).toContain("days.nds");
    expect(html).toContain("disabled");
  });
});
