import { RefreshCw, DownloadCloud } from "lucide-react";
import { t } from "../../i18n";
import { PRODUCT_NAME } from "../../shared/branding";
import { transferSize } from "../../shared/transferSize";
import { downloadPercent, type ClientUpdateInfo, type DownloadProgress } from "./updates";

export function UpdateBanner({
  update,
  progress,
  busy,
  error,
  onInstall,
}: {
  update: ClientUpdateInfo;
  progress: DownloadProgress | null;
  busy: boolean;
  error: string | null;
  onInstall: () => void;
}) {
  const percent = progress ? downloadPercent(progress) : null;
  return (
    <section className="update-banner" role="alert" aria-live="polite">
      <div className="update-icon" aria-hidden="true">
        <DownloadCloud size={22} />
      </div>
      <div className="update-copy">
        <span>{t("ACTUALIZACIÓN DISPONIBLE")}</span>
        <strong>
          {PRODUCT_NAME} {update.version} {t("ya está listo")}
        </strong>
        <p>
          {error ??
            update.notes ??
            t("Versión instalada: {version}. Descarga firmada y verificada por Tauri.", { version: update.currentVersion })}
        </p>
        {busy && (
          <div className="update-progress" aria-label={t("Progreso de actualización")}>
            <span style={{ width: `${percent ?? 12}%` }} />
          </div>
        )}
      </div>
      <button type="button" disabled={busy} onClick={onInstall}>
        {busy ? (
          <RefreshCw className="spinning" size={16} />
        ) : (
          <DownloadCloud size={16} />
        )}
        {busy
          ? progress?.downloaded
            ? transferSize(progress.downloaded, progress.total)
            : t("Descargando…")
          : error
            ? t("Reintentar")
            : t("Actualizar ahora")}
      </button>
    </section>
  );
}
