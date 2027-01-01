import { t } from "../../i18n";
import type { ProfileSummary } from "../../types";

/** Whether a profile has saves for itself. Hidden in the games where it is not possible. */
export function OwnSaves({ profile, disabled, onChange }: {
  profile: ProfileSummary;
  disabled: boolean;
  onChange: (own: boolean) => void;
}) {
  if (typeof profile.ownSaves !== "boolean") return null;
  return <div className="profile-own-saves">
    <label>
      <input type="checkbox" checked={profile.ownSaves} disabled={disabled}
        onChange={(event) => onChange(event.target.checked)} />
      {t("Partidas propias para este perfil")}
    </label>
    {profile.ownSaves && <p>
      {t("Solo verás las de este perfil, que empieza sin ninguna. Las tuyas de siempre no se tocan: vuelven solas al cerrar el juego.")}
    </p>}
  </div>;
}
