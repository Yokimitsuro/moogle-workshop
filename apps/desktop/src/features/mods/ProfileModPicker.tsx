import { Check, Plus } from "lucide-react";
import { compatibleVariant } from "./gameScope";
import { t } from "../../i18n";
import { putFirst, useFavorites } from "../../shared/favorites";
import { explainError } from "../../shared/nativeErrors";
import { useDialog, useFocusInDialog } from "../../shared/useDialog";
import type { ModSummary, ProfileSummary } from "../../types";

export function ProfileModPicker({ profile, mods, busy, error, onAssign, onClose, onBrowse }: {
  profile: ProfileSummary; mods: ModSummary[]; busy: boolean; error: string | null;
  onAssign: (mod: ModSummary) => void; onClose: () => void; onBrowse: () => void;
}) {
  const dialog = useDialog();
  useFocusInDialog(dialog, busy, profile);
  const { isFavorite } = useFavorites("mods");
  const compatible = putFirst(mods.filter((mod) => compatibleVariant(mod, profile)), (mod) => isFavorite(mod.id));
  return <dialog ref={dialog} className="profile-launch-dialog mod-profile-dialog" data-controller-dialog
    aria-labelledby="profile-mod-picker-title" onCancel={(event) => { event.preventDefault(); if (!busy) onClose(); }}>
    <h2 id="profile-mod-picker-title">{t("Añadir mods")}</h2>
    <p><strong>{profile.name}</strong></p>
    <div className="mod-profile-choices">
      {compatible.map((mod) => {
        const assigned = profile.mods.find((selection) => selection.id === mod.id);
        return <div className="mod-profile-choice" key={mod.id + "@" + mod.version}>
          <div><strong>{mod.name}</strong><small>{mod.version}</small>
            {assigned && assigned.version !== mod.version && <small>{t("Ya contiene otra versión de este mod.")}</small>}
          </div>
          <button type="button" className="secondary-button" disabled={busy || !!assigned}
            aria-label={t("Añadir") + ": " + mod.name} onClick={() => onAssign(mod)}>
            {assigned ? <Check size={15} /> : <Plus size={15} />}{assigned ? t("Añadido") : t("Añadir")}
          </button>
        </div>;
      })}
      {!compatible.length && <p>{t("No hay mods compatibles importados. Añádelos desde Mis mods o mediante URL.")}</p>}
    </div>
    {error && <p className="mod-action-error" role="alert">{explainError(error)}</p>}
    <div className="profile-launch-actions">
      <button type="button" className="secondary-button" disabled={busy} onClick={onBrowse}>{t("Mis mods")}</button>
      <button type="button" className="secondary-button" autoFocus disabled={busy} onClick={onClose}>{t("Cerrar")}</button>
    </div>
  </dialog>;
}
