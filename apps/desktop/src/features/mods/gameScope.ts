import type { ModSummary, ProfileSummary } from "../../types";

export function modsForGame(mods: ModSummary[], gameId: string): ModSummary[] {
  return gameId === "all" ? mods : mods.filter(
    (mod) => mod.variants.some((variant) => variant.games.includes(gameId)),
  );
}

export function gamesOfMod(mod: ModSummary): string[] {
  return [...new Set(mod.variants.flatMap((variant) => variant.games))];
}

export function compatibleVariant(mod: ModSummary, profile: ProfileSummary) {
  const gameId = profile.gameId;
  if (!gameId) return undefined;
  return mod.variants.find(
    (variant) => variant.games.includes(gameId) &&
      (variant.editions.length === 0 || variant.editions.includes(profile.edition)),
  );
}

export function profilesUsingRelease(profiles: ProfileSummary[], mod: Pick<ModSummary, "id" | "version">) {
  return profiles.filter((profile) => profile.mods.some((selection) =>
    selection.id === mod.id && selection.version === mod.version));
}
