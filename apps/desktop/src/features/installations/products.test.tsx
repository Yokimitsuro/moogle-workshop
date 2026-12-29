import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import type { ProductSlot, ProfileSummary } from "../../types";
import { LibraryGameCard } from "../library/LibraryGameCard";
import { ModsView } from "../mods/ModsView";
import type { ModProfiles } from "../profiles/useModProfiles";
import { InstallationChoice } from "../profiles/InstallationChoice";
import { canInstallMods, checkedInstallations, hasProfiles, moddableProducts, profileInstallation } from "./products";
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
    updates={{ outdated: [], updating: null, busy: false, update: () => Promise.resolve() }} selectedGame={gameId}
    folderMods={[]} onSelectGame={nothing} focusedMod={null} onFocusMod={nothing} onAddMods={nothing}
    onOpenCatalog={nothing} onShowProfiles={nothing} />);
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

  it("can have mods in 358/2 Days for DS, but not yet in Re:coded", () => {
    expect(mods("kh-358-2-days").match(/Add mods/g)).toHaveLength(2);
    expect(mods("kh-recoded")).toContain("will come later");
    expect(mods("kh-recoded").match(/Add mods/g)).toHaveLength(1);
    expect(["kh-358-2-days", "kh-recoded", "kh-melody-of-memory"].map(canInstallMods)).toEqual([true, false, false]);
    expect(["kh-358-2-days", "kh-recoded", "kh-melody-of-memory"].map(hasProfiles)).toEqual([true, true, false]);
  });

  it("sends the player to the catalog", () => {
    expect(mods("kh3-remind").match(/Add mods/g)).toHaveLength(2);
    const view = mods("kh-melody-of-memory");
    expect(view).toContain("bring their own installer");
    expect(view).toContain("lucide-compass");
    expect(view.match(/Add mods/g)).toHaveLength(1);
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
