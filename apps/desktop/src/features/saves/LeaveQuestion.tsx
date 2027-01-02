import { t } from "../../i18n";
import { useDialog } from "../../shared/useDialog";

/** Asks before losing what the player typed. */
export function LeaveQuestion({ onStay, onLeave }: { onStay: () => void; onLeave: () => void }) {
  const dialog = useDialog();
  return <dialog ref={dialog} className="profile-launch-dialog" data-controller-dialog
    aria-labelledby="leave-save-title" onCancel={(event) => { event.preventDefault(); onStay(); }}>
    <h2 id="leave-save-title">{t("¿Salir sin guardar?")}</h2>
    <p>{t("Se perderán los cambios que has hecho en esta partida.")}</p>
    <div className="profile-launch-actions">
      <button type="button" className="secondary-button" data-close-question onClick={onStay}>{t("Seguir editando")}</button>
      <button type="button" className="danger-button" onClick={onLeave}>{t("Salir sin guardar")}</button>
    </div>
  </dialog>;
}
