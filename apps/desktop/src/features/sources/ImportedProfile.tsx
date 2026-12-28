import { t } from "../../i18n";
import type { ModSummary, ProfileSummary } from "../../types";

export interface ImportedMod {
  mod: ModSummary;
  profile: ProfileSummary | null;
}

/** Says which profile the import used, so the player knows the mod is ready. */
export function ImportedProfile({ imported }: { imported: ImportedMod | null }) {
  const profile = imported?.profile;
  const selection = profile?.mods.find((mod) => mod.id === imported?.mod.id);
  if (!profile || !selection) return null;
  return <span>{selection.enabled
    ? t("Activado en «{profile}».", { profile: profile.name })
    : t("Está en «{profile}», desactivado.", { profile: profile.name })}</span>;
}
