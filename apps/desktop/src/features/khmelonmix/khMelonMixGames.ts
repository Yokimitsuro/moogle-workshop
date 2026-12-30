import type { KhMelonMixStatus, ProfileProduct, ProfileSummary } from "../../types";

const KH_MELONMIX_PRODUCT_ID = "khmelonmix" as const;
export const KH_MELONMIX_EDITION = "khmelonmix-ds";
export const KH_DAYS_GAME_ID = "kh-358-2-days";
export const KH_RECODED_GAME_ID = "kh-recoded";

export const khMelonMixProduct: ProfileProduct = {
  id: KH_MELONMIX_PRODUCT_ID,
  games: [KH_DAYS_GAME_ID, KH_RECODED_GAME_ID],
};

export function availableKhMelonMixGames(status: KhMelonMixStatus | null): string[] {
  if (!status?.installed) return [];
  return [
    ...(status.daysAvailable ? [KH_DAYS_GAME_ID] : []),
    ...(status.recodedAvailable ? [KH_RECODED_GAME_ID] : []),
  ];
}

export function isKhMelonMixGame(gameId: string | null): boolean {
  return gameId === KH_DAYS_GAME_ID || gameId === KH_RECODED_GAME_ID;
}

/** With mods, these games have a saved game for each profile. The emulator keeps it beside the ROM. */
export function hasOwnSavedGame(profile: ProfileSummary | null): boolean {
  return !!profile && isKhMelonMixGame(profile.gameId) && profile.mods.some((mod) => mod.enabled);
}

export function khMelonMixLaunchId(gameId: string): "days" | "recoded" | null {
  if (gameId === KH_DAYS_GAME_ID) return "days";
  if (gameId === KH_RECODED_GAME_ID) return "recoded";
  return null;
}

/** The folder is not chosen yet, or it no longer holds any of the two games. */
export function needsRoms(status: KhMelonMixStatus): boolean {
  return !status.romDirectory || (!status.issue && !status.daysAvailable && !status.recodedAvailable);
}
