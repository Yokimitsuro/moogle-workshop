import type { ModSummary, NeededMod } from "./mods";

export type ExternalSourceKind =
  | "git-repository"
  | "legacy-archive"
  | "khmod"
  | "unreal-pak"
  | "kh1pcpatch"
  | "kh2pcpatch"
  | "compcpatch"
  | "bbspcpatch"
  | "dddpcpatch"
  | "days"
  | "recoded";

export interface ExternalDownloadResponse {
  kind: ExternalSourceKind;
  state: "imported" | "quarantined" | "needs-mods";
  path: string;
  sha256: string;
  size: number;
  reused: boolean;
  verified: boolean;
  importedMod: ModSummary | null;
  importedDependencies: ModSummary[];
}

export interface RepositoryReview {
  files: string[];
  scripts: {
    target: string;
    source: string;
    sha256: string | null;
    referencedApis: string[];
    analysisIncomplete: boolean;
  }[];
  scriptsTruncated: boolean;
  token: string;
  title: string;
  author: string | null;
  description: string | null;
  icon: string | null;
  previews: string[];
  declaredGame: string | null;
  detectedGame: string | null;
  /** More games where the same mod works. */
  otherGames: string[];
  isCollection: boolean;
  supportedGames: string[];
  importableGames: string[];
  disabledOptionalAssets: number;
  commit: string;
  warnings: string[];
  /** Other mods that it needs, and whether the player already has them. */
  dependencies: NeededMod[];
  canImport: boolean;
  /** Bytes that are downloaded when it is added, apart from the repository. */
  downloadSize: number;
  /** The parts that the player can leave out. */
  options: RepositoryOption[];
  /** Only the seeds of Archipelago have it. */
  seed: { player: string } | null;
}

export interface RepositoryOption {
  id: string;
  name: string;
  /** Bytes that it adds to the download. */
  size: number;
  /** Only one of the options with the same group can be on. */
  group: string | null;
  /** The player already has it on. */
  isOn: boolean;
}

export interface PakSourceReview {
  title: string;
  sourceSha256: string;
  sourceSize: number;
  files: {
    archivePath: string;
    size: number;
    sha256: string;
  }[];
}
