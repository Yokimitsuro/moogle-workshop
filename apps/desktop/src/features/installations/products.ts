import type { InstallationCandidate, ProductSlot } from "../../types";

/** A checked installation, from Steam when there is one. */
export function preferredInstallation(
  product: ProductSlot,
): InstallationCandidate | null {
  const validated = product.installations.filter(
    (installation) => installation.validation.state === "validated",
  );
  return (
    validated.find(
      (installation) => installation.store.toLowerCase() === "steam",
    ) ??
    validated[0] ??
    null
  );
}

/** The mods of Melody of Memory bring their own installer; the catalog links to their page. */
export function canInstallMods(gameId: string): boolean {
  return gameId !== "kh-melody-of-memory";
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
  return "Kingdom Hearts";
}

export function collectionMark(productId: ProductSlot["id"]): string {
  if (productId === "kh-1.5-2.5") return "1.5+2.5";
  if (productId === "kh-2.8") return "2.8";
  if (productId === "kh-mom") return "MoM";
  return "III";
}
