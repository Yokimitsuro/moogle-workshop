export interface KhMelonMixStatus {
  supported: boolean;
  /** Whether it can also be installed inside the collection. */
  inCollection: boolean;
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
