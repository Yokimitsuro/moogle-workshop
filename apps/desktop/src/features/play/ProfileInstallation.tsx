import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { t } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import { transferSize } from "../../shared/transferSize";
import "./installation.css";
import type { ProfileSummary } from "../../types";

export interface InstallStatus {
  transactions: { id: string; state: string; files: string[] }[];
}
export interface InstallProgress {
  operationId: string; phase: string; completed: number; total: number;
  entry: number; entries: number; cancellable: boolean;
}

export function installProgressPercent(progress: InstallProgress | null): number | undefined {
  if (!progress) return undefined;
  if (progress.total <= 0) return undefined;
  return Math.floor(Math.min(1, Math.max(0, progress.completed / progress.total)) * 100);
}

export function installProgressDetail(progress: InstallProgress | null): string | null {
  if (!progress) return null;
  if (progress.phase.startsWith("downloading-")) return transferSize(progress.completed, progress.total);
  const details = [];
  if (progress.entries > 0) {
    details.push(`${Math.min(progress.entry, progress.entries)}/${progress.entries}`);
  }
  if (progress.total > 0) {
    details.push(`${Math.floor(progress.completed / progress.total * 100)}%`);
  }
  return details.length ? details.join(" · ") : null;
}

export function installPhaseLabel(phase: string): string {
  if (phase.startsWith("downloading-")) return t("Descargando…");
  if (phase === "verifying-packages") return t("Verificando paquetes…");
  if (["restoring", "rollingback", "rolledback"].includes(phase)) {
    return t("Restaurando archivos originales…");
  }
  if (phase === "launching") return t("Preparando el juego");
  if (phase.includes("preparing") || phase.includes("building") || phase.includes("patching")
    || phase.includes("reading") || phase.includes("decoding") || phase === "planned") {
    return t("Preparando archivos…");
  }
  if (phase.includes("checking") || phase.includes("verifying") || phase === "staged"
    || phase === "validated") {
    return t("Comprobando archivos…");
  }
  return t("Procesando archivos…");
}
export function cancellationProgressLabel(progress: InstallProgress | null): string {
  return t(progress?.phase === "restoring"
    ? "Cancelación solicitada; restaurando los cambios ya iniciados…"
    : "Deteniendo antes de modificar más archivos…");
}
export function needsRecovery(status: InstallStatus): boolean {
  return status.transactions.some((entry) => entry.state !== "committed");
}
export function canApply(status: InstallStatus | null, profile: ProfileSummary | null): boolean {
  return !!status && !status.transactions.length && profile?.gameId === "kh1-final-mix"
    && profile.edition === "pc-hd-1.5-2.5" && profile.mods.some((mod) => mod.enabled);
}

export function ProfileInstallation({ root, profile, onClose }: {
  root: string; profile: ProfileSummary | null; onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const running = useRef(false);
  const [status, setStatus] = useState<InstallStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [statusError, setStatusError] = useState(false);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<InstallProgress | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [result, setResult] = useState<string | null>(null);
  const operationId = useRef<string | null>(null);
  useEffect(() => {
    const origin = document.activeElement;
    const element = dialog.current;
    element?.showModal();
    let alive = true;
    invoke<InstallStatus>("profile_install_status", { root }).then(
      (value) => { if (alive) setStatus(value); },
      (reason) => { if (alive) { setStatusError(true); setError(String(reason)); } },
    );
    return () => {
      alive = false; element?.close();
      if (origin instanceof HTMLElement && origin.isConnected) origin.focus({ preventScroll: true });
    };
  }, [root]);
  useEffect(() => {
    if (!busy) return;
    let alive = true;
    let timer: ReturnType<typeof setTimeout>;
    async function poll() {
      try {
        const next = await invoke<InstallProgress | null>("profile_install_progress");
        if (alive && next?.operationId === operationId.current) setProgress(next);
      } catch { /* The operation result remains authoritative; polling can retry. */ }
      if (alive) timer = setTimeout(() => void poll(), 250);
    }
    void poll();
    return () => { alive = false; clearTimeout(timer); };
  }, [busy]);
  async function run(restore: boolean) {
    if (running.current || !confirmed) return;
    running.current = true;
    setBusy(true); setError(null); setResult(null); setCancelling(false);
    const id = crypto.randomUUID();
    operationId.current = id;
    setProgress({ operationId: id, phase: "checking", completed: 0, total: 0,
      entry: 0, entries: 0, cancellable: !restore });
    try {
      setStatus(await invoke<InstallStatus>("run_profile_install", {
        root, profileId: profile?.id ?? null, language: "dt", restore, confirmed, operationId: id,
      }));
      setStatusError(false);
      setResult(t(restore ? "Originales restaurados." : "Cambios instalados. Puedes cerrar esta ventana e iniciar el juego."));
    } catch (reason) {
      setError(String(reason));
      try {
        setStatus(await invoke<InstallStatus>("profile_install_status", { root }));
        setStatusError(false);
      } catch { setStatus(null); setStatusError(true); }
    } finally {
      running.current = false; setBusy(false); setProgress(null); setConfirmed(false);
      operationId.current = null;
    }
  }
  async function cancel() {
    if (!operationId.current || cancelling || !progress?.cancellable) return;
    setCancelling(true);
    try {
      await invoke("cancel_profile_install", { operationId: operationId.current });
      // Read-only work stops cooperatively. If rollback already crossed its
      // write boundary, it finishes safely in the background without keeping
      // this dialog open.
      onClose();
    }
    catch (reason) { setError(String(reason)); setCancelling(false); }
  }
  const recover = status ? needsRecovery(status) : false;
  const percent = installProgressPercent(progress);
  const progressDetail = installProgressDetail(progress);
  return <dialog ref={dialog} className="profile-launch-dialog installation-dialog" data-controller-dialog
    aria-labelledby="installation-title" onCancel={(event) => { event.preventDefault(); if (!running.current) onClose(); }}>
    <h2 id="installation-title">{t("Recuperación de la instalación")}</h2>
    {profile && <p>{t("Perfil")}: <strong>{profile.name}</strong></p>}
    <code className="installation-root">{root}</code>
    {profile ? <>
      <p>{t("Se reconstruyen solo los contenedores afectados, con copia de seguridad. Esta función es experimental; todavía no se ha validado jugando en una instalación real.")}</p>
      <p>{t("Los scripts Lua y otros cambios no compatibles bloquean el perfil completo. No se omiten mods.")}</p>
    </> : <p>{t("Devuelve los archivos del juego a como estaban antes de usar mods. Tus mods y perfiles se conservan.")}</p>}
    <div className="installation-status" role="status">
      {statusError ? t("No se pudo leer la recuperación. No se permite instalar.")
        : !status ? t("Comprobando instalación…")
        : recover ? t("Hay una operación interrumpida. Restaura antes de jugar.")
        : status.transactions.length ? t("Hay cambios instalados. Restaura antes de cambiar de perfil.")
        : t("No hay cambios instalados por Moogle Workshop.")}
    </div>
    {!!status?.transactions.length && <details>
      <summary>{t("Archivos que modifica")}</summary>
      <ul className="installation-files">{status.transactions.flatMap((entry) =>
        entry.files.map((file) => <li key={entry.id + file}><code>{file}</code></li>))}</ul>
    </details>}
    {error && <p className="installation-error" role="alert">{explainError(error)}</p>}
    {result && <p className="installation-result" role="status">{result}</p>}
    {busy && <div className="installation-progress" aria-live="polite">
      <div className="installation-progress-header">
        <strong>{cancelling
          ? cancellationProgressLabel(progress)
          : installPhaseLabel(progress?.phase ?? "checking")}</strong>
        {progressDetail && <span>{progressDetail}</span>}
      </div>
      <progress aria-label={t("Procesando archivos…")} max={100} value={percent} />
      <p>{t("No cierres la aplicación ni inicies el juego hasta terminar.")}</p>
    </div>}
    {!busy && <label className="installation-consent">
      <input type="checkbox" checked={confirmed} onChange={(e) => setConfirmed(e.target.checked)} />
      <span>{t("Confirmo esta carpeta y que el juego está cerrado y sus actualizaciones detenidas. Steam puede permanecer abierto.")}</span>
    </label>}
    <div className="profile-launch-actions">
      <button type="button" className="secondary-button" data-close-installation disabled={busy} autoFocus
        onClick={() => { if (!running.current) onClose(); }}>{t("Cerrar")}</button>
      {busy ? <button type="button" className="secondary-button" disabled={cancelling || !progress?.cancellable}
        onClick={() => void cancel()}>{t("Cancelar")}</button> : <>
        <button type="button" className="secondary-button" disabled={!confirmed || statusError || !status?.transactions.length}
          onClick={() => void run(true)}>{t("Restaurar originales")}</button>
        {profile && <button type="button" className="primary-button" disabled={!confirmed || statusError || !canApply(status, profile)}
          onClick={() => void run(false)}>{t("Aplicar perfil")}</button>}
      </>}
    </div>
  </dialog>;
}
