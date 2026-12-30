import type { InstallProgress } from "../../api/play";
import { t } from "../../i18n";
import { cancellationProgressLabel, installPhaseLabel, installProgressDetail,
  installProgressPercent } from "./installProgress";

/** How much is done while the files of a game change. */
export function InstallProgressPanel({ progress, cancelling = false }: {
  progress: InstallProgress | null; cancelling?: boolean;
}) {
  const detail = installProgressDetail(progress);
  return <div className="installation-progress" role="status">
    <div className="installation-progress-header">
      <strong>{cancelling
        ? cancellationProgressLabel(progress)
        : installPhaseLabel(progress?.phase ?? "checking")}</strong>
      {detail && <span>{detail}</span>}
    </div>
    <progress aria-label={t("Procesando archivos…")} max={100} value={installProgressPercent(progress)} />
    <p>{t("No cierres la aplicación ni inicies el juego hasta terminar.")}</p>
  </div>;
}
