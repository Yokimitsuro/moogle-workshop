export interface CatalogMod {
  /** `Owner/Name` on GitHub. */
  repository: string;
  description: string | null;
  games: string[];
  stars: number;
  updatedAt: string | null;
  /** Imported packages use this identifier followed by a dot and the game. */
  packageId: string;
  /** None of its games accepts mods from this application. */
  linkOnly: boolean;
}

export interface CatalogDetails {
  icon: string | null;
  importable: boolean;
}

export interface Catalog {
  mods: CatalogMod[];
  complete: boolean;
}
