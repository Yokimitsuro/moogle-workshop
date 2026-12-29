import { KH_MELONMIX_EDITION } from "../khmelonmix/khMelonMixGames";
import type { ProfileProduct, ProfileProductId, ProfileSummary } from "../../types";

const editions: Record<ProfileProductId, string> = {
  "kh-1.5-2.5": "pc-hd-1.5-2.5",
  "kh-2.8": "pc-hd-2.8",
  kh3: "pc-kh3-remind",
  "kh-mom": "pc-melody-of-memory",
  "kh-days-port": "pc-days-port",
  "kh-coded-port": "pc-coded-port",
  khmelonmix: KH_MELONMIX_EDITION,
};

export type GameProfileChoices = Record<string, string | null>;
export const gameProfileStorageKey = "moogle-workshop.game-profiles.v1";

export function profilesForGame(profiles: ProfileSummary[], product: ProfileProduct, gameId: string) {
  if (!product.games.includes(gameId)) return [];
  return profiles.filter((profile) => profile.gameId === gameId &&
    profile.productId === product.id && profile.edition === editions[product.id]);
}

export function readGameProfileChoices(raw: string | null): GameProfileChoices {
  try {
    const value: unknown = JSON.parse(raw ?? "{}");
    if (!value || typeof value !== "object" || Array.isArray(value)) return {};
    return Object.fromEntries(Object.entries(value).filter(([key, id]) =>
      key.startsWith("kh") && (id === null || (typeof id === "string" && id.length <= 256))));
  } catch { return {}; }
}

export function chosenGameProfile(profiles: ProfileSummary[], choices: GameProfileChoices,
  gameId: string): ProfileSummary | null {
  // A deleted or explicitly cleared choice must never silently select another profile.
  const id = choices[gameId];
  return profiles.find((profile) => profile.id === id && profile.gameId === gameId) ?? null;
}

export function seedGameProfileChoices(choices: GameProfileChoices, profiles: ProfileSummary[],
  legacyActiveId: string | null): GameProfileChoices {
  const active = profiles.find((profile) => profile.id === legacyActiveId);
  if (!active?.gameId || Object.hasOwn(choices, active.gameId)) return choices;
  return { ...choices, [active.gameId]: active.id };
}
