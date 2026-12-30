import { useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { t } from "../../i18n";
import { transferSize } from "../../shared/transferSize";

export interface ImportProgress {
  operationId: string;
  stage: string;
  completed: number;
  total: number | null;
  cancellable: boolean;
}
export interface ImportOperation {
  operationId: string;
  onProgress: (progress: ImportProgress) => void;
}

export async function invokeImport<T>(
  command: string, args: Record<string, unknown>, operation: ImportOperation,
): Promise<T> {
  // Register before invoking, so even a short native job cannot outrun its listener.
  const unlisten = await listen<ImportProgress>("mod-operation-progress", ({ payload }) => {
    if (payload.operationId === operation.operationId) operation.onProgress(payload);
  });
  try {
    return await invoke<T>(command, { ...args, operationId: operation.operationId });
  } finally { unlisten(); }
}

export function operationPercent(progress: ImportProgress): number | undefined {
  if (!progress.total || progress.total < 0) return undefined;
  return Math.min(100, Math.max(0, Math.floor(progress.completed / progress.total * 100)));
}

export function isImportCancelled(reason: unknown): boolean {
  return (reason instanceof Error ? reason.message : String(reason)) === "operation_cancelled";
}

export function useImportOperation() {
  const active = useRef<string | null>(null);
  const [progress, setProgress] = useState<ImportProgress | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  async function run<T>(
    action: (operation: ImportOperation) => Promise<T>,
    cancelledNotice = t("Importación cancelada. No se ha cambiado el juego ni la biblioteca."),
  ): Promise<T> {
    if (active.current) throw new Error(t("Ya hay una importación en curso."));
    const operationId = crypto.randomUUID();
    active.current = operationId;
    setNotice(null);
    setCancelling(false);
    setProgress({ operationId, stage: "starting", completed: 0, total: null, cancellable: false });
    try {
      return await action({
        operationId,
        onProgress: (next) => {
          if (active.current === next.operationId) setProgress(next);
        },
      });
    } catch (reason) {
      if (isImportCancelled(reason)) setNotice(cancelledNotice);
      throw reason;
    } finally {
      if (active.current === operationId) {
        active.current = null;
        setProgress(null);
        setCancelling(false);
      }
    }
  }

  async function cancel() {
    const operationId = active.current;
    if (!operationId || !progress?.cancellable || cancelling) return;
    setCancelling(true);
    try {
      const accepted = await invoke<boolean>("cancel_mod_operation", { operationId });
      if (active.current === operationId && !accepted) {
        setCancelling(false);
        setProgress((current) => current && { ...current, cancellable: false });
      }
    } catch (reason) {
      if (active.current === operationId) {
        setCancelling(false);
        setNotice(reason instanceof Error ? reason.message : String(reason));
      }
    }
  }

  return { progress, cancelling, notice, run, cancel };
}

export type ImportOperationRunner = ReturnType<typeof useImportOperation>["run"];

export function ImportProgressPanel({ progress, cancelling, cancel }: {
  progress: ImportProgress; cancelling: boolean; cancel: () => Promise<void>;
}) {
  const stages: Record<string, string> = {
    starting: t("Preparando…"),
    connecting: t("Conectando…"),
    downloading: t("Descargando…"),
    receiving: t("Descargando…"),
    dependencies: t("Descargando dependencias…"),
    checkout: t("Preparando archivos…"),
    "reading-archive": t("Leyendo archivo…"),
    "inspecting-pak": t("Leyendo archivo…"),
    extracting: t("Extrayendo archivo…"),
    reviewing: t("Leyendo el mod…"),
    "reading-game": t("Leyendo el juego…"),
    "extracting-game": t("Extrayendo el juego…"),
    comparing: t("Comparando con el juego…"),
    hashing: t("Comprobando archivos…"),
    packing: t("Creando paquete…"),
    "wrapping-pak": t("Creando paquete…"),
    "hashing-package": t("Comprobando paquete…"),
    verifying: t("Verificando contenido…"),
    copying: t("Guardando paquete…"),
    saving: t("Finalizando…"),
    moving: t("Moviendo tus mods…"),
    "moving-tools": t("Moviendo tus herramientas…"),
  };
  const percent = operationPercent(progress);
  // Git only lets the size of the whole download be estimated.
  const estimated = progress.stage === "receiving";
  const amount = estimated || ["downloading", "moving", "moving-tools", "extracting-game"].includes(progress.stage)
    ? transferSize(progress.completed, progress.total, estimated)
    : percent === undefined ? null : `${percent}%`;
  const label = cancelling ? t("Cancelando y limpiando…") : stages[progress.stage] ?? t("Importando…");
  return <section className="import-progress-panel" aria-label={t("Progreso de importación")}>
    <div className="import-progress-copy">
      <div role="status"><strong>{label}</strong>{amount && !cancelling && <span>{amount}</span>}</div>
      <progress max={100} value={cancelling ? undefined : percent} aria-label={label} />
      <small>{t("El juego no se modifica.")}</small>
    </div>
    <button className="secondary-button" type="button" disabled={!progress.cancellable || cancelling} onClick={() => void cancel()}>
      {t("Cancelar")}
    </button>
  </section>;
}
