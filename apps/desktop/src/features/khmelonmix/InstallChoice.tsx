import { FolderOpen, HardDriveDownload, PackageCheck, TriangleAlert } from "lucide-react";
import { t } from "../../i18n";
import type { InstallMode } from "./useKhMelonMixTool";

/** Where to install it: with the collection or in a folder of its own. */
export function InstallChoice({
  root, inCollection, mode, standaloneRoot, confirmed, needsConfirmation, busy, onMode, onChooseFolder, onConfirm,
}: {
  root: string | null;
  /** On Linux it always has its own folder. */
  inCollection: boolean;
  mode: InstallMode;
  standaloneRoot: string | null;
  confirmed: boolean;
  needsConfirmation: boolean;
  busy: boolean;
  onMode: (mode: InstallMode) => void;
  onChooseFolder: () => void;
  onConfirm: (confirmed: boolean) => void;
}) {
  return (
    <div className="tool-setup">
      {inCollection ? (
        <>
          <h3>{t("¿Cómo quieres instalarlo?")}</h3>
          <div className="tool-mode-grid" role="radiogroup" aria-label={t("Modo de instalación")}>
            <button type="button" role="radio" aria-checked={mode === "collection"}
              className={mode === "collection" ? "selected" : ""} onClick={() => onMode("collection")}
              disabled={!root}>
              <PackageCheck size={21} />
              <span><strong>{t("Integrado en la colección")}</strong><small>{t("Sustituye el launcher con una copia recuperable y permite iniciar desde la colección de Steam.")}</small></span>
            </button>
            <button type="button" role="radio" aria-checked={mode === "standalone"}
              className={mode === "standalone" ? "selected" : ""} onClick={() => onMode("standalone")}>
              <HardDriveDownload size={21} />
              <span><strong>{t("Sin colección")}</strong><small>{t("Instala todos los archivos oficiales en una carpeta vacía independiente.")}</small></span>
            </button>
          </div>
        </>
      ) : (
        <p>{t("Instala todos los archivos oficiales en una carpeta vacía independiente.")}</p>
      )}
      {mode === "collection" && !root && (
        <p className="tool-warning"><TriangleAlert size={18} />{t("Primero configura una instalación válida de KH 1.5+2.5, o elige Sin colección.")}</p>
      )}
      {mode === "standalone" && (
        <button type="button" className="secondary-button" onClick={() => onChooseFolder()} disabled={busy}>
          <FolderOpen size={16} />
          {standaloneRoot ? t("Cambiar carpeta vacía") : t("Elegir carpeta vacía")}
        </button>
      )}
      {standaloneRoot && mode === "standalone" && <code className="tool-path">{standaloneRoot}</code>}
      {needsConfirmation && (
        <label className="tool-confirm">
          <input type="checkbox" checked={confirmed}
            onChange={(event) => onConfirm(event.currentTarget.checked)} />
          <span>{t("Crear una copia recuperable del launcher actual y activar la integración de la colección.")}</span>
        </label>
      )}
    </div>
  );
}
