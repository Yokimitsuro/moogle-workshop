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
