import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import type { ProductSlot, ProfileSummary } from "../../types";
import { LibraryGameCard } from "../library/LibraryGameCard";
import { ModsView } from "../mods/ModsView";
import type { ModProfiles } from "../profiles/useModProfiles";
import { InstallationChoice } from "../profiles/InstallationChoice";
import { checkedInstallations, profileInstallation } from "./products";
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
    profiles={{ mods: [] } as unknown as ModProfiles} locked={false}
    updates={{ outdated: [], updating: null, checking: false, notice: null, busy: false,
      check: () => Promise.resolve(), update: () => Promise.resolve() }} selectedGame={gameId}
    folderMods={[]} onSelectGame={nothing} onlyFavorites={false} onOnlyFavorites={nothing} focusedMod={null} onFocusMod={nothing} onAddMods={nothing}
    onOpenCatalog={nothing} onShowProfiles={nothing} />);
}

describe("every game", () => {
  beforeEach(() => setLocalePreference("en"));

  it("has profiles, and its files can be restored", () => {
    const productCard = (product: ProductSlot) => renderToStaticMarkup(<ProductCard product={product} busy={false}
      onSelect={nothing} onForget={nothing} onRestore={nothing} onManage={nothing} />);
    for (const product of [kh3, melody]) {
      expect(gameCard(product)).toContain("game-profile-picker");
      expect(gameCard(product)).toContain("Ready to play · Epic");
      expect(productCard(product)).toContain("Restore originals");
    }
    // The name of the game is already the title.
    expect(productCard(melody).match(/Melody of Memory/g)).toHaveLength(1);
  });

  it("accepts mods, from a file or from the catalog", () => {
    for (const game of ["kh3-remind", "kh-melody-of-memory", "kh-358-2-days", "kh-recoded"]) {
      expect(mods(game).match(/Add mods/g)).toHaveLength(2);
      expect(mods(game)).toContain("lucide-compass");
    }
  });
});

describe("a game that is not in the stores", () => {
  const port = (download: ProductSlot["download"], installations: ProductSlot["installations"] = []): ProductSlot => ({
    id: "kh-days-port", displayName: "KINGDOM HEARTS 358/2 Days (PC)", games: ["kh-358-2-days-port"], download, installations });
  const card = (product: ProductSlot, opened = false) => renderToStaticMarkup(<ProductCard product={product} busy={false}
    setup={{ opened, working: false, disabled: false, onGet: nothing }}
    onSelect={nothing} onForget={nothing} onRestore={nothing} onManage={nothing} />);

  beforeEach(() => setLocalePreference("en"));

  it("can be installed from its card, or found in its page", () => {
    expect(card(port("setup"))).toContain("Install</button>");
    expect(card(port("setup"))).toContain("your own copy");
    expect(card(port("setup"), true)).toContain("Follow the steps of the installer");
    expect(card(port("page"))).toContain("Go to the download");
    expect(card(port("page"), true)).not.toContain("installer");
  });

  it("does not offer it when there is nothing to get", () => {
    expect(card(port("setup", [installation]))).not.toContain("Install</button>");
    expect(card(kh3)).not.toContain("Install</button>");
    expect(card(port(null))).toContain("If it is installed, choose its folder.");
  });
});

describe("a game that is installed twice", () => {
  const steam = { ...installation, store: "Steam", root: "C:\\Steam\\KH" };
  const epic = { ...installation, root: "D:\\Games\\KH" };
  const broken = { ...installation, root: "E:\\KH", validation: { ...installation.validation, state: "not-validated" as const } };
  const twice: ProductSlot = { id: "kh-1.5-2.5", displayName: "KINGDOM HEARTS HD 1.5+2.5 ReMIX",
    games: ["kh2-final-mix"], installations: [broken, epic, steam, { ...steam, store: "Manual", root: "c:\\steam\\kh" }] };
  const profile: ProfileSummary = { id: "p", name: "Critical Mix", productId: "kh-1.5-2.5", edition: "pc-hd-1.5-2.5",
    gameId: "kh2-final-mix", mods: [] };
  const choice = (product: ProductSlot, installationRoot: string | null) => renderToStaticMarkup(
    <InstallationChoice product={product} profile={{ ...profile, installation: installationRoot }}
      disabled={false} onChoose={nothing} />);

  beforeEach(() => setLocalePreference("en"));

  it("lists each folder once and prefers Steam", () => {
    expect(checkedInstallations(twice)).toEqual([steam, epic]);
    expect(profileInstallation(twice, null)).toBe(steam);
    expect(profileInstallation(twice, profile)).toBe(steam);
  });

  it("uses the folder of the profile, and never another one", () => {
    expect(profileInstallation(twice, { ...profile, installation: "d:\\games\\kh" })).toBe(epic);
    expect(profileInstallation(twice, { ...profile, installation: "F:\\Gone" })).toBeNull();
  });

  it("asks only when there is something to choose", () => {
    expect(choice({ ...twice, installations: [steam] }, null)).toBe("");
    expect(choice(twice, epic.root)).toMatch(/aria-pressed="true"[^>]*>Epic</);
    expect(choice(twice, null)).toMatch(/aria-pressed="true"[^>]*>Steam</);
    expect(choice({ ...twice, installations: [steam] }, "F:\\Gone")).toContain("cannot be found any more: F:\\Gone");
  });

  it("can restore each one", () => {
    const card = renderToStaticMarkup(<ProductCard product={twice} busy={false}
      onSelect={nothing} onForget={nothing} onRestore={nothing} onManage={nothing} />);
    expect(card).toContain("Restore originals · Steam");
    expect(card).toContain("Restore originals · Epic");
  });
});
