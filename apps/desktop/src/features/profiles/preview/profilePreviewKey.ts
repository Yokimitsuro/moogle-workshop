import type { ModSummary, ProfileSummary } from "../../../types";

/** A preview belongs to one exact profile selection and package location, not the editor's global ID. */
export function profilePreviewKey(profile: ProfileSummary, packages: ModSummary[]): string {
  const locations = new Map(packages.map((mod) => [JSON.stringify([mod.id, mod.version]), mod.path]));
  return JSON.stringify([profile.id, profile.gameId, profile.edition, profile.productId,
    profile.mods.map((mod) => [mod.id, mod.version, mod.variantId, mod.enabled, mod.priority,
      (mod.options ?? []).map((option) => [option.id, option.enabled]),
      locations.get(JSON.stringify([mod.id, mod.version])) ?? null])]);
}
