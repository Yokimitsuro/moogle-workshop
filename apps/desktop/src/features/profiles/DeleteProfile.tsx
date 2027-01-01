import { useState } from "react";
import { t } from "../../i18n";
import { hasOwnSavedGame } from "../khmelonmix/khMelonMixGames";
import type { ProfileSummary } from "../../types";

/** Asks before deleting a profile, and whether its saves go with it. */
export function DeleteProfile({ profile, disabled, onDelete, onCancel }: {
  profile: ProfileSummary;
  disabled: boolean;
  onDelete: (withSaves: boolean) => void;
  onCancel: () => void;
}) {
  const [withSaves, setWithSaves] = useState(false);
  return <div className="profile-delete-confirm" role="group" aria-label={t("Confirmar borrado de perfil")}>
    <p>{t("Se borrará este perfil. Los mods importados y los archivos del juego se conservan.")}
      {hasOwnSavedGame(profile) && " " + t("La partida de este perfil no se borra, pero dejará de usarse.")}</p>
    {profile.ownSaves && <label>
      <input type="checkbox" checked={withSaves} disabled={disabled}
        onChange={(event) => setWithSaves(event.target.checked)} />
      {t("Borrar también sus partidas")}
    </label>}
    <button type="button" className="danger-button" disabled={disabled}
      onClick={() => onDelete(withSaves)}>{t("Sí, borrar perfil")}</button>
    <button type="button" className="secondary-button" autoFocus disabled={disabled}
      onClick={onCancel}>{t("Cancelar")}</button>
  </div>;
}
