import type { InstallationCandidate, ProductSlot, ProfileSummary } from "../../types";
import { KH_RECODED_GAME_ID } from "../khmelonmix/khMelonMixGames";

const sameFolder = (left: string, right: string) => left.toLowerCase() === right.toLowerCase();

/** The checked installations of a collection. Steam goes first, and no folder is repeated. */
export function checkedInstallations(product: ProductSlot): InstallationCandidate[] {
  const isSteam = (installation: InstallationCandidate) => installation.store.toLowerCase() === "steam";
  return product.installations
    .filter((installation) => installation.validation.state === "validated")
    .sort((left, right) => Number(isSteam(right)) - Number(isSteam(left)))
    .filter((installation, index, all) =>
      all.findIndex((other) => sameFolder(other.root, installation.root)) === index);
}

export function preferredInstallation(product: ProductSlot): InstallationCandidate | null {
  return checkedInstallations(product)[0] ?? null;
}

/** The one that a profile plays with. Null when the chosen folder is not there any more. */
export function profileInstallation(
  product: ProductSlot, profile: ProfileSummary | null,
): InstallationCandidate | null {
  const chosen = profile?.installation;
  if (!chosen) return preferredInstallation(product);
  return checkedInstallations(product).find((installation) => sameFolder(installation.root, chosen)) ?? null;
}

/** The mods of Melody of Memory bring their own installer. The ones of Re:coded cannot be used yet. */
export function canInstallMods(gameId: string): boolean {
  return gameId !== "kh-melody-of-memory" && gameId !== KH_RECODED_GAME_ID;
}

/** Re:coded has profiles too, for when its mods can be used. */
export function hasProfiles(gameId: string): boolean {
  return canInstallMods(gameId) || gameId === KH_RECODED_GAME_ID;
}

/** Only the games that can have profiles. */
export function moddableProducts(products: ProductSlot[]): ProductSlot[] {
  return products
    .map((product) => ({ ...product, games: product.games.filter(canInstallMods) }))
    .filter((product) => product.games.length > 0);
}

export function shortProductName(productId: string) {
  if (productId === "kh-1.5-2.5") return "KH 1.5+2.5";
  if (productId === "kh-2.8") return "KH 2.8";
  if (productId === "kh3") return "KH3";
  if (productId === "kh-mom") return "MoM";
  if (productId === "kh-days-port") return "358/2 Days (PC)";
  if (productId === "kh-coded-port") return "coded (PC)";
  return "Kingdom Hearts";
}

export function collectionMark(productId: ProductSlot["id"]): string {
  if (productId === "kh-1.5-2.5") return "1.5+2.5";
  if (productId === "kh-2.8") return "2.8";
  if (productId === "kh-mom") return "MoM";
  if (productId === "kh-days-port") return "358/2";
  if (productId === "kh-coded-port") return "coded";
  return "III";
}
