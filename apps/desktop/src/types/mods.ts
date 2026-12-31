export interface ModVariantSummary {
  id: string;
  games: string[];
  editions: string[];
  operationCount: number;
  options?: ModOptionSummary[];
}

export interface ModOptionSummary {
  id: string;
  name: string;
  operationCount: number;
  /** Only one of the options with the same group can be on. */
  group?: string | null;
}

/** Another mod that one needs. */
export interface NeededMod {
  name: string;
  url: string;
  /** The player already has it. */
  isInstalled: boolean;
}

export interface ModSummary {
  /** Only just after importing it: the profiles that have it. The games are not changed yet. */
  autoProfileIds?: string[];
  /** Only just after importing it: the player has to choose its profile. */
  needsProfile?: boolean;
  /** The other mods that are missing. With any of them, this one was not added. */
  needed?: NeededMod[];
  id: string;
  version: string;
  name: string;
  authors: string[];
  path: string;
  variants: ModVariantSummary[];
}

/** What the page of a mod shows. */
export interface ModPresentation {
  description: string | null;
  repositoryUrl: string | null;
  icon: string | null;
  previews: string[];
}

export interface ModFilePage {
  total: number;
  offset: number;
  files: { kind: "replace" | "add" | "remove"; target: string; variant: string }[];
}

/** A mod of the library that has a newer version. */
export type OutdatedMod = Pick<ModSummary, "id" | "version">;

export interface NewModVersions {
  outdated: OutdatedMod[];
  /** How many mods could not be checked, for example without internet. */
  unanswered: number;
}
