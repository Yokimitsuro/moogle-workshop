import { ShieldCheck, SlidersHorizontal } from "lucide-react";
import { t } from "../../i18n";
import type { ProfileSummary } from "../../types";
import { ImportedProfile, type ImportedMod } from "./ImportedProfile";

/** Says that a seed is ready, and takes the player to its profile. */
export function SeedResult({ imported, onShow }: {
  imported: ImportedMod[];
  onShow: (profile: ProfileSummary) => void;
}) {
  const seed = imported.at(-1);
  const profile = seed?.profiles.at(0);
  return <div className="quarantine-result" role="status">
    <ShieldCheck size={18} />
    <div>
      <strong>{t("Tu seed ya tiene su perfil")}</strong>
      {seed && <ImportedProfile imported={seed} />}
    </div>
    {profile && <button type="button" className="secondary-button" onClick={() => onShow(profile)}>
      <SlidersHorizontal size={16} />
      {t("Ver perfil")}
    </button>}
  </div>;
}
