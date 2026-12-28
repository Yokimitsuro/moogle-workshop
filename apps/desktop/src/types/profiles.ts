import type { ProfileProductId } from "./installations";
import type { ModOptionSummary } from "./mods";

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
