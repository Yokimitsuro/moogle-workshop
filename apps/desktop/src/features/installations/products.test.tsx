import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import type { ProductSlot } from "../../types";
import { LibraryGameCard } from "../library/LibraryGameCard";
import { ModsView } from "../mods/ModsView";
import type { ModProfiles } from "../profiles/useModProfiles";
import { moddableProducts } from "./products";
import { ProductCard } from "./ProductCard";

const installation = { store: "Epic", version: "1.0", root: "D:\\Games\\KH_MoM",
  validation: { state: "validated" as const, marker: null, issues: [] } };
const melody: ProductSlot = { id: "kh-mom", displayName: "KINGDOM HEARTS Melody of Memory",
  games: ["kh-melody-of-memory"], installations: [installation] };
const kh3: ProductSlot = { id: "kh3", displayName: "KINGDOM HEARTS III + Re Mind",
  games: ["kh3-remind"], installations: [installation] };
const nothing = () => undefined;

function gameCard(product: ProductSlot) {
  return renderToStaticMarkup(<LibraryGameCard product={product} gameId={product.games[0]} profiles={[]}
    selected={null} locked={false} launching={false} onSelectProfile={nothing} onShowMods={nothing}
    onPlay={nothing} onConfigure={nothing} />);
}

function mods(gameId: string) {
  return renderToStaticMarkup(<ModsView products={[kh3, melody]} melonMixGames={[]}
    profiles={{ mods: [] } as unknown as ModProfiles} locked={false} selectedGame={gameId}
    onSelectGame={nothing} focusedMod={null} onFocusMod={nothing} onAddMods={nothing} onOpenCatalog={nothing} />);
}

describe("a game whose mods cannot be installed", () => {
  beforeEach(() => setLocalePreference("en"));

  it("can be played, but it has no profiles", () => {
    expect(gameCard(kh3)).toContain("game-profile-picker");
    const card = gameCard(melody);
    expect(card).not.toContain("game-profile-picker");
    expect(card).toContain("Ready to play · Epic");
    expect(card).toContain(">Play</button>");
    expect(moddableProducts([kh3, melody])).toEqual([kh3]);
  });

  it("has nothing to restore", () => {
    const card = (product: ProductSlot) => renderToStaticMarkup(<ProductCard product={product} busy={false}
      onSelect={nothing} onForget={nothing} onRestore={nothing} onManage={nothing} />);
    expect(card(kh3)).toContain("Restore originals");
    expect(card(melody)).not.toContain("Restore originals");
    expect(card(melody)).toContain("Choose folder");
    // The name of the game is already the title.
    expect(card(melody).match(/Melody of Memory/g)).toHaveLength(1);
  });

  it("sends the player to the catalog", () => {
    expect(mods("kh3-remind").match(/Add mods/g)).toHaveLength(2);
    const view = mods("kh-melody-of-memory");
    expect(view).toContain("bring their own installer");
    expect(view).toContain("lucide-compass");
    expect(view.match(/Add mods/g)).toHaveLength(1);
  });
});
