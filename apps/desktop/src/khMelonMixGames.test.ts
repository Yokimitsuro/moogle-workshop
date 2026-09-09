import { describe, expect, it } from "vitest";
import {
  availableKhMelonMixGames,
  isKhMelonMixGame,
  khMelonMixLaunchId,
  KH_DAYS_GAME_ID,
  KH_RECODED_GAME_ID,
} from "./khMelonMixGames";
import type { KhMelonMixStatus } from "./types";

function status(overrides: Partial<KhMelonMixStatus> = {}): KhMelonMixStatus {
  return {
    supported: true,
    configured: true,
    installationMode: "collection",
    version: "0.9.3",
    installationRoot: "C:/Games/KH",
    executablePath: "C:/Games/KH/Image/melon/MelonMix.exe",
    installed: true,
    managed: true,
    needsReplacementConfirmation: false,
    romDirectory: "C:/ROMs",
    daysAvailable: true,
    recodedAvailable: true,
    assetsInstalled: false,
    issue: null,
    ...overrides,
  };
}

describe("KHMelonMix game scope", () => {
  it("only exposes games whose ROM is available in an installed integration", () => {
    expect(availableKhMelonMixGames(null)).toEqual([]);
    expect(availableKhMelonMixGames(status({ installed: false }))).toEqual([]);
    expect(availableKhMelonMixGames(status({ recodedAvailable: false })))
      .toEqual([KH_DAYS_GAME_ID]);
  });

  it("maps stable profile game ids to launch arguments", () => {
    expect(isKhMelonMixGame(KH_DAYS_GAME_ID)).toBe(true);
    expect(isKhMelonMixGame(KH_RECODED_GAME_ID)).toBe(true);
    expect(khMelonMixLaunchId(KH_DAYS_GAME_ID)).toBe("days");
    expect(khMelonMixLaunchId(KH_RECODED_GAME_ID)).toBe("recoded");
    expect(khMelonMixLaunchId("kh1-final-mix")).toBeNull();
  });
});
