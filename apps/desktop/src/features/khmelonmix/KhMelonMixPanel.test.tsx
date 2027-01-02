import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import { InstallChoice } from "./InstallChoice";
import { KhMelonMixPanel } from "./KhMelonMixPanel";
import { useKhMelonMix } from "./useKhMelonMix";

function Panel() {
  return <KhMelonMixPanel tool={useKhMelonMix(null, true, () => undefined)} />;
}

describe("KHMelonMix settings panel", () => {
  beforeEach(() => setLocalePreference("en"));

  it("offers standalone setup when a collection is unavailable", () => {
    const html = renderToStaticMarkup(<Panel />);
    expect(html).toContain("KHMelonMix");
    expect(html).toContain("Without the collection");
    expect(html).toContain("Integrated with the collection");
    expect(html).toContain("disabled");
  });

  it("only asks for a folder where the collection cannot have it", () => {
    const nothing = () => undefined;
    const html = renderToStaticMarkup(
      <InstallChoice root="/games/KH" inCollection={false} mode="standalone" standaloneRoot={null}
        confirmed={false} needsConfirmation={false} busy={false} onMode={nothing}
        onChooseFolder={nothing} onConfirm={nothing} />,
    );
    expect(html).not.toContain("Integrated with the collection");
    expect(html).toContain("Choose empty folder");
  });
});
