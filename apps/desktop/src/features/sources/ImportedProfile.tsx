import { t } from "../../i18n";
import type { ModSummary, ProfileSummary } from "../../types";

export interface ImportedMod {
  mod: ModSummary;
  /** One for each game where it can be played. */
  profiles: ProfileSummary[];
}

/** Says which profiles the import used, so the player knows the mod is ready. */
export function ImportedProfile({ imported }: { imported: ImportedMod | null }) {
  return imported?.profiles.map((profile) => {
    const selection = profile.mods.find((mod) => mod.id === imported.mod.id);
    return selection && <span key={profile.id}>{selection.enabled
      ? t("Activado en «{profile}».", { profile: profile.name })
      : t("Está en «{profile}», desactivado.", { profile: profile.name })}</span>;
  });
}
