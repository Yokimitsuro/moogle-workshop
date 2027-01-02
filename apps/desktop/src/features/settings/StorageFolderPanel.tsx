import { useEffect, useRef, useState } from "react";
import { FolderOpen, HardDrive, RotateCcw, Wrench } from "lucide-react";
import {
  chooseStorageFolder, loadStorageFolder, moveStorageFolder, openStorageFolder,
  type StorageFolder, type StoredThings,
} from "../../api/storageFolders";
import { t } from "../../i18n";
import { explainError, errorText } from "../../shared/nativeErrors";
import { transferSize } from "../../shared/transferSize";
import { isImportCancelled, type ImportOperationRunner } from "../sources/importOperation";

const words = {
  mods: () => ({
    icon: HardDrive,
    title: t("Carpeta de los mods"),
    help: t("Aquí se guardan los mods que añades y los archivos que se preparan para jugar. Si la cambias, tus mods se mueven solos."),
    choose: t("Elige dónde guardar los mods"),
    cancelled: t("Operación cancelada. Tus mods siguen donde estaban."),
    moved: t("Listo. Tus mods ya están en esta carpeta."),
  }),
  tools: () => ({
    icon: Wrench,
    title: t("Carpeta de las herramientas"),
    help: t("Aquí se instalan las herramientas. Si la cambias, las que tienes se mueven solas, con lo que hayas guardado en ellas."),
    choose: t("Elige dónde guardar las herramientas"),
    cancelled: t("Operación cancelada. Tus herramientas siguen donde estaban."),
    moved: t("Listo. Tus herramientas ya están en esta carpeta."),
  }),
};

/** Shows where the mods or the tools are, and moves them to another folder. */
export function StorageFolderPanel({ things, run, disabled, onMoved, onError }: {
  things: StoredThings;
  run: ImportOperationRunner;
  disabled: boolean;
  onMoved: () => void;
  /** Says what went wrong when the player is already on another page. */
  onError: (message: string) => void;
}) {
  const [folder, setFolder] = useState<StorageFolder | null>(null);
  const [busy, setBusy] = useState(false);
  const [moved, setMoved] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const isShown = useRef(true);

  useEffect(() => {
    isShown.current = true;
    return () => { isShown.current = false; };
  }, []);

  useEffect(() => {
    let alive = true;
    loadStorageFolder(things).then(
      (value) => { if (alive) setFolder(value); },
      (reason: unknown) => { if (alive) setError(errorText(reason)); },
    );
    return () => { alive = false; };
  }, [things]);

  async function attempt(action: () => Promise<void>) {
    setBusy(true); setError(null); setMoved(false);
    try { await action(); }
    catch (reason) {
      if (!isImportCancelled(reason)) (isShown.current ? setError : onError)(errorText(reason));
    }
    finally { setBusy(false); }
  }

  async function move(target: string | null) {
    setFolder(await run((operation) => moveStorageFolder(things, target, operation), words[things]().cancelled));
    setMoved(true);
    onMoved();
  }

  if (!folder && !error) return null;
  return <StorageFolderView things={things} folder={folder} busy={busy || disabled} moved={moved} error={error}
    onOpen={() => void attempt(() => openStorageFolder(things))}
    onReset={() => void attempt(() => move(null))}
    onChange={() => void attempt(async () => {
      const target = await chooseStorageFolder(words[things]().choose);
      if (target) await move(target);
    })} />;
}

export function StorageFolderView({ things, folder, busy, moved, error, onOpen, onReset, onChange }: {
  things: StoredThings; folder: StorageFolder | null; busy: boolean; moved: boolean; error: string | null;
  onOpen: () => void; onReset: () => void; onChange: () => void;
}) {
  const { icon: Icon, title, help, moved: done } = words[things]();
  const titleId = `${things}-folder-title`;
  return <section className="preferences-panel storage-folder" aria-labelledby={titleId}>
    <h2 id={titleId}><Icon size={20} /> {title}</h2>
    <p>{help}</p>
    {folder && <div className="storage-folder-path">
      <code title={folder.folder}>{folder.folder}</code>
      <span>{transferSize(folder.size, null)}</span>
    </div>}
    <div className="storage-folder-actions">
      <button type="button" className="secondary-button" disabled={busy} onClick={onChange}>
        <FolderOpen size={16} />{t("Cambiar carpeta")}</button>
      <button type="button" className="secondary-button" disabled={busy} onClick={onOpen}>{t("Abrir carpeta")}</button>
      {folder?.chosen && <button type="button" className="secondary-button" disabled={busy} onClick={onReset}>
        <RotateCcw size={16} />{t("Volver a la carpeta de siempre")}</button>}
    </div>
    {moved && <p role="status">{done}</p>}
    {error && <p className="installation-error" role="alert">{explainError(error)}</p>}
  </section>;
}
