import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import type { KhMelonMixStatus, ProfileSummary } from "../../types";
import { ProfileCard } from "../profiles/ProfileCard";
import { KhMelonMixLibraryGames } from "./KhMelonMixLibraryGames";
import { KH_DAYS_GAME_ID, KH_RECODED_GAME_ID } from "./khMelonMixGames";

const nothing = () => undefined;
const status = { installed: true, romDirectory: "C:/ROMs", daysAvailable: true, recodedAvailable: true } as KhMelonMixStatus;

function profile(enabled: boolean, gameId = KH_DAYS_GAME_ID): ProfileSummary {
  return { id: "days", name: "Days", productId: "khmelonmix", edition: "khmelonmix-ds", gameId,
    installation: null, folderMods: {}, mods: [{ id: "friend", version: "1.0.0", name: "Playable friend",
      variantId: "ds", enabled, priority: 0, options: [] }] };
}

function game(gameId: string, selected: ProfileSummary | null = null, launching: string | null = null) {
  return renderToStaticMarkup(<KhMelonMixLibraryGames status={status} profiles={[]} selectedGame={gameId}
    selectedProfile={() => selected} launchingGame={launching} onSelectProfile={nothing} onShowMods={nothing}
    onPlay={nothing} onConfigure={nothing} />);
}

function card(shown: ProfileSummary) {
  return renderToStaticMarkup(<ProfileCard profile={shown} packages={[]} folderMods={[]} active
    busy={false} launching={false} canPlay installationChoice={null} onAddMods={nothing} onPlay={nothing}
    onActivate={nothing} onToggle={nothing} onToggleOption={nothing} onToggleFolderMod={nothing} onMove={nothing}
    onRename={async () => true} onDelete={nothing} onOwnSaves={nothing} onRemoveMod={nothing} />);
}

describe("the Nintendo DS games of the library", () => {
  beforeEach(() => setLocalePreference("en"));

  it("offer mods", () => {
    expect(game(KH_DAYS_GAME_ID)).toContain("</svg>Mods</button>");
    expect(game(KH_RECODED_GAME_ID)).toContain("</svg>Mods</button>");
  });

  it("say when the mods are being prepared", () => {
    const text = "Preparing the game with your mods";
    expect(game(KH_DAYS_GAME_ID, profile(true), KH_DAYS_GAME_ID)).toContain(text);
    // Without mods there is nothing to prepare.
    expect(game(KH_DAYS_GAME_ID, profile(false), KH_DAYS_GAME_ID)).not.toContain(text);
    expect(game(KH_DAYS_GAME_ID, profile(true))).not.toContain(text);
  });

  it("have another saved game when they are played with mods", () => {
    expect(card(profile(true))).toContain("this profile has its own saved game");
    expect(card(profile(true, KH_RECODED_GAME_ID))).toContain("this profile has its own saved game");
    expect(card(profile(false))).not.toContain("its own saved game");
  });
});
