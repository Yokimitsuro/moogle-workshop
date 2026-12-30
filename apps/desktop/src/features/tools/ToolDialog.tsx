import { Download, Trash2 } from "lucide-react";
import { useEffect, useRef } from "react";
import { t } from "../../i18n";
import { catalogOwner } from "../catalog/catalogFilters";

export interface ToolQuestion {
  kind: "install" | "remove";
  repository: string;
  title: string;
}

/** Asks once before a program is installed, and before a tool is deleted. */
export function ToolDialog({ question, onAccept, onClose }: {
  question: ToolQuestion; onAccept: () => void; onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const element = dialog.current;
    element?.showModal();
    return () => element?.close();
  }, []);
  const { kind, repository, title } = question;
  const isInstall = kind === "install";
  return <dialog ref={dialog} className="profile-launch-dialog" data-controller-dialog
    aria-labelledby="tool-question-title" onCancel={(event) => { event.preventDefault(); onClose(); }}>
    <h2 id="tool-question-title">{isInstall
      ? t("¿Instalar {name}?", { name: title })
      : t("¿Desinstalar {name}?", { name: title })}</h2>
    <p>{isInstall
      ? t("Es un programa de {author}. Moogle Workshop no lo revisa: instálalo solo si confías en su autor.", { author: catalogOwner(repository) })
      : t("Se borra su carpeta, con todo lo que hayas guardado dentro.")}</p>
    <div className="profile-launch-actions">
      <button type="button" className="secondary-button" data-close-tool-question onClick={onClose}>{t("Cancelar")}</button>
      {isInstall
        ? <button type="button" autoFocus className="primary-button" onClick={onAccept}><Download size={15} />{t("Instalar")}</button>
        : <button type="button" className="danger-button" onClick={onAccept}><Trash2 size={15} />{t("Desinstalar")}</button>}
    </div>
  </dialog>;
}
