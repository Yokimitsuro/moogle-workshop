/** What GitHub says of a repository. */
export interface ListedRepository {
  /** `Owner/Name` on GitHub. */
  repository: string;
  description: string | null;
  games: string[];
  stars: number;
  updatedAt: string | null;
}

export interface CatalogMod extends ListedRepository {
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
