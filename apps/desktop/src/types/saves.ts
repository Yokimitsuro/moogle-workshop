/** A save can only be copied over one of the same kind. */
export type SaveKind =
  | "kh1" | "kh1-first" | "re-com" | "com" | "com-riku" | "kh2" | "kh2-first" | "kh2-japan" | "bbs" | "bbs-first"
  | "ddd" | "ddd3ds" | "kh02" | "kh3" | "kh3-ps4" | "melody" | "days" | "recoded";

export interface SaveSummary {
  level: number | null;
  munny: number | null;
  /** The time of play. */
  seconds: number | null;
  place: string | null;
  /** The day of the story, in 358/2 Days. */
  day: number | null;
  /** In the games that have several. */
  character: string | null;
}

export interface SaveSlot {
  /** Different for each one of its file. */
  name: string;
  /** The one that the game shows. */
  number: number | null;
  game: string;
  kind: SaveKind;
  problem: "damaged" | "other-version" | null;
  summary: SaveSummary;
  /** Unix time, in seconds. */
  modified: number | null;
  /** It changes with the save. */
  mark: string;
}

/** The saves of a file, or of a folder. */
export interface SaveFile {
  path: string;
  /** The only game that it can have. A memory card can have any of them. */
  game: string | null;
  slots: SaveSlot[];
  /** The kind of save that can be added without losing another one. */
  newSlot: SaveKind | null;
  readOnly: boolean;
  canUndo: boolean;
}

/** A file of a game of this computer. */
export interface FoundSaves {
  game: string;
  /** Where the game was bought, or the program that plays it. */
  store: "steam" | "epic" | "microsoft" | "melonmix" | "port";
  /** What is different in two files of the same game. */
  account: string;
  /** The saves are only for this profile. */
  profile: string | null;
  file: SaveFile;
}

export interface ComputerSaves {
  saves: FoundSaves[];
  /** Why some of them could not be read. */
  problems: string[];
}

/** What can be changed in a save. */
export interface SaveField {
  id: string;
  label: string;
  /** What the game calls it, such as `Hi-Potion`. */
  name: string | null;
  value: number;
  min: number;
  max: number;
  /** The only values that it can have. Empty when any number is right. */
  choices: { value: number; label: string }[];
}

export interface SaveSection {
  id: string;
  /** Such as the name of a character. */
  name: string | null;
  fields: SaveField[];
}

/** One save of a file. */
export interface SlotPlace {
  path: string;
  slot: string;
  /** The one of the save that the player sees. Nothing is done when the game has saved in its place. */
  mark: string;
}

export type CopyTarget = "new" | { replace: string };
