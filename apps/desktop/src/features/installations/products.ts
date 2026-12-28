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

export function shortProductName(productId: string) {
  if (productId === "kh-1.5-2.5") return "KH 1.5+2.5";
  if (productId === "kh-2.8") return "KH 2.8";
  if (productId === "kh3") return "KH3";
  return "Kingdom Hearts";
}

export function collectionMark(productId: ProductSlot["id"]): string {
  if (productId === "kh-1.5-2.5") return "1.5+2.5";
  if (productId === "kh-2.8") return "2.8";
  return "III";
}
