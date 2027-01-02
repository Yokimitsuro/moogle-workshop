import { DownloadCloud, RefreshCw, Sparkles } from "lucide-react";
import { t } from "../../i18n";
import { PRODUCT_NAME } from "../../shared/branding";
import { explainError } from "../../shared/nativeErrors";
import type { ClientUpdate } from "../updates/useClientUpdate";

/** Looks for a new version of the application without closing it. */
export function UpdatePanel({ update, onShowNews }: { update: ClientUpdate; onShowNews: () => void }) {
  const { available, checking, updating, currentVersion, notice, error } = update;
  return <section className="preferences-panel update-panel" aria-labelledby="update-panel-title">
    <div>
      <h2 id="update-panel-title"><DownloadCloud size={20} /> {PRODUCT_NAME} {currentVersion}</h2>
      <p role="status">{available
        ? t("La versión {version} está lista para instalar.", { version: available.version })
        : notice ?? t("Al abrir la aplicación se busca si hay una versión nueva.")}</p>
      {error && <p className="installation-error" role="alert">{explainError(error)}</p>}
    </div>
    <div className="update-actions">
      <button type="button" className="secondary-button" onClick={onShowNews}>
        <Sparkles size={16} />{t("Ver novedades")}
      </button>
      {available
        ? <button type="button" className="primary-button" disabled={updating} onClick={() => void update.install()}>
          <DownloadCloud size={16} />{updating ? t("Descargando…") : t("Actualizar ahora")}
        </button>
        : <button type="button" className="secondary-button" disabled={checking} onClick={() => void update.check()}>
          <RefreshCw className={checking ? "spinning" : ""} size={16} />
          {checking ? t("Buscando…") : t("Buscar actualizaciones")}
        </button>}
    </div>
  </section>;
}
