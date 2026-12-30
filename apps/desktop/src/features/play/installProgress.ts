import type { InstallProgress, InstallStatus } from "../../api/play";
import { t } from "../../i18n";
import { transferSize } from "../../shared/transferSize";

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
