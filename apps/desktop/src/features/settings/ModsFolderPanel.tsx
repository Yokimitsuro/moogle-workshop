import { useEffect, useState } from "react";
import { FolderOpen, HardDrive, RotateCcw } from "lucide-react";
import { chooseModsFolder, loadModsFolder, moveModsFolder, openModsFolder, type ModsFolder } from "../../api/modsFolder";
import { t } from "../../i18n";
import { explainError, errorText } from "../../shared/nativeErrors";
import { transferSize } from "../../shared/transferSize";
import { isImportCancelled, type ImportOperationRunner } from "../sources/importOperation";

/** Shows where the mods are and moves them to another folder. */
export function ModsFolderPanel({ run, disabled, onMoved }: {
  run: ImportOperationRunner;
  disabled: boolean;
  onMoved: () => void;
}) {
  const [folder, setFolder] = useState<ModsFolder | null>(null);
  const [busy, setBusy] = useState(false);
  const [moved, setMoved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    loadModsFolder().then(
      (value) => { if (alive) setFolder(value); },
      (reason: unknown) => { if (alive) setError(errorText(reason)); },
    );
    return () => { alive = false; };
  }, []);

  async function attempt(action: () => Promise<void>) {
    setBusy(true); setError(null); setMoved(false);
    try { await action(); }
    catch (reason) { if (!isImportCancelled(reason)) setError(errorText(reason)); }
    finally { setBusy(false); }
  }

  async function move(target: string | null) {
    setFolder(await run((operation) => moveModsFolder(target, operation),
      t("Operación cancelada. Tus mods siguen donde estaban.")));
    setMoved(true);
    onMoved();
  }

  if (!folder && !error) return null;
  return <ModsFolderView folder={folder} busy={busy || disabled} moved={moved} error={error}
    onOpen={() => void attempt(openModsFolder)}
    onReset={() => void attempt(() => move(null))}
    onChange={() => void attempt(async () => {
      const target = await chooseModsFolder();
      if (target) await move(target);
    })} />;
}

export function ModsFolderView({ folder, busy, moved, error, onOpen, onReset, onChange }: {
  folder: ModsFolder | null; busy: boolean; moved: boolean; error: string | null;
  onOpen: () => void; onReset: () => void; onChange: () => void;
}) {
  return <section className="preferences-panel mods-folder" aria-labelledby="mods-folder-title">
    <h2 id="mods-folder-title"><HardDrive size={20} /> {t("Carpeta de los mods")}</h2>
    <p>{t("Aquí se guardan los mods que añades y los archivos que se preparan para jugar. Si la cambias, tus mods se mueven solos.")}</p>
    {folder && <div className="mods-folder-path">
      <code title={folder.folder}>{folder.folder}</code>
      <span>{transferSize(folder.size, null)}</span>
    </div>}
    <div className="mods-folder-actions">
      <button type="button" className="secondary-button" disabled={busy} onClick={onChange}>
        <FolderOpen size={16} />{t("Cambiar carpeta")}</button>
      <button type="button" className="secondary-button" disabled={busy} onClick={onOpen}>{t("Abrir carpeta")}</button>
      {folder?.chosen && <button type="button" className="secondary-button" disabled={busy} onClick={onReset}>
        <RotateCcw size={16} />{t("Volver a la carpeta de siempre")}</button>}
    </div>
    {moved && <p role="status">{t("Listo. Tus mods ya están en esta carpeta.")}</p>}
    {error && <p className="installation-error" role="alert">{explainError(error)}</p>}
  </section>;
}
