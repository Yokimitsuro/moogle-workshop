import { useEffect, useRef, useState } from "react";
import { getInstallProgress, getInstallStatus, restoreGame,
  type InstallProgress, type InstallStatus } from "../../api/play";
import { t } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import { useDialog } from "../../shared/useDialog";
import { InstallProgressPanel } from "./InstallProgressPanel";
import { needsRecovery } from "./installProgress";
import "./installation.css";

/** Gives a game its original files back. It cannot be cancelled: half of the files would be worse. */
export function GameRecovery({ root, onClose }: { root: string; onClose: () => void }) {
  const dialog = useDialog();
  const operationId = useRef<string | null>(null);
  const [status, setStatus] = useState<InstallStatus | null>(null);
  const [statusError, setStatusError] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<InstallProgress | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [restored, setRestored] = useState(false);

  useEffect(() => {
    let alive = true;
    getInstallStatus(root).then(
      (value) => { if (alive) setStatus(value); },
      (reason) => { if (alive) { setStatusError(true); setError(String(reason)); } },
    );
    return () => { alive = false; };
  }, [root]);

  useEffect(() => {
    if (!busy) return;
    let alive = true;
    let timer: ReturnType<typeof setTimeout>;
    async function poll() {
      try {
        const next = await getInstallProgress();
        if (alive && next?.operationId === operationId.current) setProgress(next);
      } catch { /* The result of the operation says if it worked. This is asked again. */ }
      if (alive) timer = setTimeout(() => void poll(), 250);
    }
    void poll();
    return () => { alive = false; clearTimeout(timer); };
  }, [busy]);

  async function restore() {
    if (operationId.current || !confirmed) return;
    const id = crypto.randomUUID();
    operationId.current = id;
    setBusy(true); setError(null); setRestored(false);
    try {
      setStatus(await restoreGame(root, confirmed, id));
      setStatusError(false);
      setRestored(true);
    } catch (reason) {
      setError(String(reason));
      try {
        setStatus(await getInstallStatus(root));
        setStatusError(false);
      } catch { setStatus(null); setStatusError(true); }
    } finally {
      operationId.current = null;
      setBusy(false); setProgress(null); setConfirmed(false);
    }
  }

  const close = () => { if (!operationId.current) onClose(); };
  return <dialog ref={dialog} className="profile-launch-dialog installation-dialog" data-controller-dialog
    aria-labelledby="installation-title" onCancel={(event) => { event.preventDefault(); close(); }}>
    <h2 id="installation-title">{t("Recuperación de la instalación")}</h2>
    <code className="installation-root">{root}</code>
    <p>{t("Devuelve los archivos del juego a como estaban antes de usar mods. Tus mods y perfiles se conservan.")}</p>
    <div className="installation-status" role="status">
      {statusError ? t("No se pudo leer la recuperación. No se permite instalar.")
        : !status ? t("Comprobando instalación…")
        : needsRecovery(status) ? t("Hay una operación interrumpida. Restaura antes de jugar.")
        : status.transactions.length ? t("Hay cambios instalados. Restaura antes de cambiar de perfil.")
        : t("No hay cambios instalados por Moogle Workshop.")}
    </div>
    {!!status?.transactions.length && <details>
      <summary>{t("Archivos que modifica")}</summary>
      <ul className="installation-files">{status.transactions.flatMap((entry) =>
        entry.files.map((file) => <li key={entry.id + file}><code>{file}</code></li>))}</ul>
    </details>}
    {error && <p className="installation-error" role="alert">{explainError(error)}</p>}
    {restored && <p className="installation-result" role="status">{t("Originales restaurados.")}</p>}
    {busy ? <InstallProgressPanel progress={progress} /> : <label className="installation-consent">
      <input type="checkbox" checked={confirmed} onChange={(event) => setConfirmed(event.target.checked)} />
      <span>{t("Confirmo esta carpeta y que el juego está cerrado y sus actualizaciones detenidas. Steam puede permanecer abierto.")}</span>
    </label>}
    <div className="profile-launch-actions">
      <button type="button" className="secondary-button" data-close-installation disabled={busy} autoFocus
        onClick={close}>{t("Cerrar")}</button>
      <button type="button" className="secondary-button"
        disabled={busy || !confirmed || statusError || !status?.transactions.length}
        onClick={() => void restore()}>{t("Restaurar originales")}</button>
    </div>
  </dialog>;
}
