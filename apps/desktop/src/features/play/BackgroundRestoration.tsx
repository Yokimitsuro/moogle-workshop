import type { InstallProgress } from "../../api/play";
import { t } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import { cancellationProgressLabel, installProgressDetail, installProgressPercent } from "./installProgress";

/** The files of a cancelled preparation go back to their place while the player does other things. */
export function BackgroundRestoration({ gameName, busy, error, progress, onClose }: {
  gameName: string; busy: boolean; error: string | null; progress: InstallProgress | null;
  onClose: () => void;
}) {
  const percent = installProgressPercent(progress);
  const detail = installProgressDetail(progress);
  return <aside className="background-restoration" data-background-installation
    role={error ? "alert" : "status"}
    aria-live="polite" aria-labelledby="background-restoration-title">
    <div className="background-restoration-copy">
      <strong id="background-restoration-title">
        {busy ? t("La restauración segura continúa en segundo plano")
          : error ? t("La restauración necesita atención") : t("Restauración completada")}
      </strong>
      <span>{gameName}</span>
      {busy && <small>{t("Puedes seguir usando Moogle Workshop. Mantén la aplicación abierta y no inicies ningún juego hasta que termine.")}</small>}
      {!busy && error && <small>{t("No se pudo completar la restauración. Abre Recuperación en Ajustes antes de volver a jugar.")}</small>}
    </div>
    {busy && <div className="background-restoration-progress">
      <div><span>{cancellationProgressLabel(progress)}</span>{detail && <span>{detail}</span>}</div>
      <progress aria-label={t("Procesando archivos…")} max={100} value={percent} />
    </div>}
    {!busy && error && <p className="installation-error">{explainError(error)}</p>}
    {!busy && <button type="button" className="secondary-button" data-close-installation
      onClick={onClose}>{t("Cerrar")}</button>}
  </aside>;
}
