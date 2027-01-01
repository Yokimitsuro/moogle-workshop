import type { ModSummary } from "./mods";

export interface ModIcon {
  path: string;
  /** The picture itself, to show it. */
  image: string;
}

/** The files of a mod, or the ones of one of its options. */
export interface ModPartReview {
  files: string[];
  size: number;
  /** How many files are the same as in the game. They are not part of the mod. */
  unchanged: number;
  /** Files that the game does not use. */
  leftOut: string[];
  /** Files for the same place as another one. */
  repeated: string[];
  /** Files that the installed game does not have. */
  unknown: string[];
}

/** A part of the mod that the player can turn on. */
export interface ModOptionReview extends ModPartReview {
  name: string;
  folder: string;
}

/** The files of a folder, seen as a mod of one game. */
export interface ModFolderReview extends ModPartReview {
  name: string;
  author: string | null;
  description: string | null;
  icon: ModIcon | null;
  options: ModOptionReview[];
  /** What the `mod.yml` of the folder says. */
  groups: ModChoices["groups"];
  needs: ModChoices["needs"];
  runsCode: boolean;
  /** Whether the files were compared with the installed game. Some games do not need it. */
  compared: "yes" | "no" | "notNeeded";
}

/** The files of the last release of a repository, for a mod that uses them. */
export interface PublishedFiles {
  /** The `author/repository`. */
  repository: string;
  version: string;
  files: { name: string; size: number }[];
  /** The ones that have nothing for the game. */
  leftOut: string[];
}

/** A file of a release that the mod uses. Without an option, it is always used. */
export interface ReleaseModFile {
  name: string;
  option: string | null;
}

/** What the player must know before extracting a game. */
export interface ExtractionInfo {
  /** What the files take, in bytes. Nobody knows it before reading some games. */
  original: number | null;
  /** The high-definition pictures and sounds, when they are optional. */
  remastered: number | null;
  /** The game is encrypted, and only the player can have the key. */
  key: "aes" | "password" | null;
}

export interface ExtractedGame {
  folder: string;
  files: number;
  /** Files that nobody knows how to extract yet. */
  missing: number;
}

export interface ModChoices {
  /** The group of each option that has one, by the name of the option. Only one of a group can be on. */
  groups: Record<string, string>;
  /** The other mods that it needs: their address in GitHub, or `author/repository`. */
  needs: string[];
}

export interface ModDetails extends ModChoices {
  name: string;
  author: string;
  version: string;
  description: string;
}

/** `folder` is where the folder of the mod is made, with its `mod.yml`. */
export type ModDestination = { kind: "library" } | { kind: "file" | "folder"; path: string };

export interface CreatedMod {
  review: ModFolderReview;
  /** The file or the folder of the mod. */
  path: string | null;
  /** The large files are apart, for a release of GitHub. */
  hasRelease: boolean;
  /** Only when it was added to the library. */
  importedMod: ModSummary | null;
}
