import type { ProductSlot } from "./types";

export type LibraryCollection = "all" | ProductSlot["id"] | "kh-358-2-days" | "kh-recoded";

/** Preserve the catalog index (and collection color) when narrowing the library. */
export function libraryGames(products: ProductSlot[], collection: LibraryCollection) {
  return products.flatMap((product, index) =>
    collection === "all" || product.id === collection
      ? product.games.map((gameId) => ({ product, index, gameId }))
      : [],
  );
}

export type ActiveView = "library" | "catalog" | "source" | "mods" | "profiles" | "settings";

const views = new Set<ActiveView>([
  "library",
  "catalog",
  "source",
  "mods",
  "profiles",
  "settings",
]);

export function parseActiveView(value: string | null): ActiveView {
  return value && views.has(value as ActiveView)
    ? (value as ActiveView)
    : "library";
}
