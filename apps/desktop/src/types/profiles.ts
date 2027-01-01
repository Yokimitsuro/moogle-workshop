import type { ProfileProductId } from "./installations";
import type { ModOptionSummary, ModSummary } from "./mods";

export interface ProfileModSummary {
  id: string;
  version: string;
  name: string;
  variantId: string;
  enabled: boolean;
  priority: number;
  options?: ProfileModOptionSummary[];
}

export interface ProfileModOptionSummary extends ModOptionSummary {
  enabled: boolean;
}

export interface ProfileSummary {
  id: string;
  name: string;
  productId: ProfileProductId | "custom";
  edition: string;
  gameId: string | null;
  /** Folder of the game chosen for this profile. Without it, the usual one is used. */
  installation?: string | null;
  /** Whether it has saves for itself. Null in the games where it is not possible. */
  ownSaves?: boolean | null;
  mods: ProfileModSummary[];
  /** Mods of the folder of the game that this profile turns on or off. */
  folderMods?: Record<string, boolean>;
  /** The place of those mods in the list, with the same numbers as the priority of `mods`. */
  folderOrder?: Record<string, number>;
}

/** A mod that the player put in the folder of the game. */
export interface FolderMod {
  folder: string;
  name: string;
  author: string | null;
  description: string | null;
  enabled: boolean;
}

export interface ProfileState {
  activeProfile: string | null;
  profiles: ProfileSummary[];
}

/** The mods and the profiles after changing both. */
export interface LibraryState {
  mods: ModSummary[];
  profiles: ProfileState;
}
