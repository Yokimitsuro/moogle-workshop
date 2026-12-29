import type { ModSummary } from "./mods";

export interface ModIcon {
  path: string;
  /** The picture itself, to show it. */
  image: string;
}

/** The files of a folder, seen as a mod of one game. */
export interface ModFolderReview {
  name: string;
  author: string | null;
  description: string | null;
  icon: ModIcon | null;
  files: string[];
  size: number;
  /** Files that the game does not use. */
  leftOut: string[];
  /** Files for the same place as another one. */
  repeated: string[];
  /** Files that the installed game does not have. */
  unknown: string[];
  runsCode: boolean;
  /** Whether the files were compared with the installed game. Some games do not need it. */
  compared: "yes" | "no" | "notNeeded";
}

export interface ModDetails {
  name: string;
  author: string;
  version: string;
  description: string;
}

export interface CreatedMod {
  review: ModFolderReview;
  /** Only when it was added to the library. */
  importedMod: ModSummary | null;
}
