export interface ValidationResult {
  state: "validated" | "metadata-only" | "not-validated";
  marker: string | null;
  issues: string[];
}

export interface InstallationCandidate {
  store: string;
  version: string;
  root: string;
  validation: ValidationResult;
}

export type PcProductId = "kh-1.5-2.5" | "kh-2.8" | "kh3";
export type ProfileProductId = PcProductId | "khmelonmix";

export interface ProfileProduct {
  id: ProfileProductId;
  games: string[];
}

export interface ProductSlot extends ProfileProduct {
  id: PcProductId;
  displayName: string;
  games: string[];
  installations: InstallationCandidate[];
}

export interface ThemeArt {
  url: string;
  /** An installed game could still provide a better picture. */
  replaceable: boolean;
}

export interface DiscoveryResponse {
  detectedCount: number;
  products: ProductSlot[];
  warnings: string[];
}

export interface ManualValidationResponse {
  productId: ProductSlot["id"];
  displayName: string;
  root: string;
  validation: ValidationResult;
}

export interface LaunchResponse {
  productId: ProductSlot["id"];
  gameId: string;
  method: "executable";
  target: string;
}

export interface KhMelonMixStatus {
  supported: boolean;
  configured: boolean;
  installationMode: "standalone" | "collection" | null;
  version: string;
  installationRoot: string;
  executablePath: string;
  installed: boolean;
  managed: boolean;
  needsReplacementConfirmation: boolean;
  romDirectory: string | null;
  daysAvailable: boolean;
  recodedAvailable: boolean;
  assetsInstalled: boolean;
  issue: string | null;
}

export interface KhMelonMixUpdateStatus {
  currentVersion: string;
  latestVersion: string;
  available: boolean;
  releaseUrl: string;
  assetsUrl: string;
}

export interface KhMelonMixProgress {
  operationId: string;
  phase: string;
  completed: number;
  total: number;
  cancellable: boolean;
}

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
}

export interface ModSummary {
  /** Import-only convenience result; never means game files were patched. */
  autoProfileId?: string;
  id: string;
  version: string;
  name: string;
  authors: string[];
  path: string;
  variants: ModVariantSummary[];
}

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

export interface ExternalDownloadResponse {
  kind:
    | "git-repository"
    | "legacy-archive"
    | "khmod"
    | "unreal-pak"
    | "kh1pcpatch"
    | "kh2pcpatch"
    | "compcpatch"
    | "bbspcpatch"
    | "dddpcpatch";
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
  isCollection: boolean;
  supportedGames: string[];
  importableGames: string[];
  disabledOptionalAssets: number;
  commit: string;
  warnings: string[];
  dependencies: { name: string; url: string }[];
  canImport: boolean;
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
  mods: ProfileModSummary[];
}

export interface ProfileState {
  activeProfile: string | null;
  profiles: ProfileSummary[];
}

export type ResolutionIssue =
  | {
      kind: "missingDependency";
      source: string;
      dependency: string;
      requirement: string;
    }
  | {
      kind: "disabledDependency";
      source: string;
      dependency: string;
    }
  | {
      kind: "incompatibleDependencyVersion";
      source: string;
      dependency: string;
      actual: string;
      requirement: string;
    }
  | {
      kind: "declaredConflict";
      first: string;
      second: string;
    }
  | {
      kind: "dependencyCycle";
      mods: string[];
    };

export interface ResolutionReport {
  profile: string;
  ordered: {
    package: { mod_id: string; version: string };
    variantId: string;
    priority: number;
  }[];
  issues: ResolutionIssue[];
}

export interface PlanTargetPreview {
  kind: "path" | "opaque";
  value: string;
}

export interface PatchOperationPreview {
  order: number;
  sourceMod: string;
  action: "replace" | "add" | "remove" | "copy_original" | "list_patch" | "transform";
  target: PlanTargetPreview;
  contentPath: string | null;
  size: number | null;
}

export interface PatchConflictPreview {
  target: PlanTargetPreview;
  mods: string[];
}

export interface PatchPlanPreview {
  previewId: string;
  pageSize: number;
  operationOffset: number;
  conflictOffset: number;
  operationCount: number;
  requiredStagingBytes: number;
  verifiedPackages: number;
  conflictCount: number;
  installationBound: boolean;
  operations: PatchOperationPreview[];
  conflicts: PatchConflictPreview[];
}
