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

export interface ProductSlot {
  id: "kh-1.5-2.5" | "kh-2.8" | "kh3";
  displayName: string;
  games: string[];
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

export interface ModVariantSummary {
  id: string;
  games: string[];
  editions: string[];
  operationCount: number;
}

export interface ModSummary {
  id: string;
  version: string;
  name: string;
  authors: string[];
  path: string;
  variants: ModVariantSummary[];
}
