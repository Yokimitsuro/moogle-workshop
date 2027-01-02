import { X } from "lucide-react";
import { t } from "../../i18n";
import { transferSize } from "../../shared/transferSize";
import type { KhMelonMixProgress } from "../../types";

function progressLabel(phase: string): string {
  const labels: Record<string, string> = {
    checking: "Comprobando instalación…",
    downloading: "Descargando…",
    validating: "Comprobando paquete…",
    planned: "Preparando archivos…",
    staging: "Preparando archivos…",
    staged: "Comprobando archivos…",
    validated: "Comprobando archivos…",
    backedup: "Creando copia de recuperación…",
    backup: "Creando copia de recuperación…",
    committing: "Finalizando…",
    installing: "Finalizando…",
    committed: "Finalizando…",
    restoring: "Restaurando archivos originales…",
  };
  return t(labels[phase] ?? phase);
}

export function OperationProgress({ progress, cancelling, onCancel }: {
  progress: KhMelonMixProgress; cancelling: boolean; onCancel: () => void;
}) {
  const percent = progress.total
    ? Math.min(100, Math.round((progress.completed / progress.total) * 100))
    : null;
  return (
    <div className="tool-progress" role="status">
      <div><strong>{progressLabel(progress.phase)}</strong><span>{progress.phase === "downloading" ? transferSize(progress.completed, progress.total)
        : percent === null ? "…" : `${percent}%`}</span></div>
      <progress max={progress.total || undefined} value={progress.total ? progress.completed : undefined} />
      {progress.cancellable && (
        <button type="button" className="secondary-button" disabled={cancelling} onClick={onCancel}>
          <X size={16} /> {cancelling ? t("Cancelando y limpiando…") : t("Cancelar")}
        </button>
      )}
    </div>
  );
}
