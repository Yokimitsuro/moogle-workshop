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

export type PcProductId = "kh-1.5-2.5" | "kh-2.8" | "kh3" | "kh-mom" | "kh-days-port" | "kh-coded-port";

export type ProfileProductId = PcProductId | "khmelonmix";

export interface ProfileProduct {
  id: ProfileProductId;
  games: string[];
}

export interface ProductSlot extends ProfileProduct {
  id: PcProductId;
  displayName: string;
  games: string[];
  /** How to get it, when it is not in the stores. */
  download?: "setup" | "page" | null;
  installations: InstallationCandidate[];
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
