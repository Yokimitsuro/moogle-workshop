import type { ModSummary } from "./mods";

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
  state: "imported" | "quarantined";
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
  dependencies: { name: string; url: string }[];
  canImport: boolean;
  /** Bytes that are downloaded when it is added, apart from the repository. */
  downloadSize: number;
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
