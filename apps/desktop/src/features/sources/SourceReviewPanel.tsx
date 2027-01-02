import { CheckCircle2, RefreshCw, TriangleAlert, DownloadCloud } from "lucide-react";
import { t } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import type { ProductSlot, ProfileSummary } from "../../types";
import type { ExternalSourceReview } from "./externalSources";
import { SeedResult } from "./SeedResult";
import { SourceResult } from "./SourceResult";
import { SourceTarget } from "./SourceTarget";
import type { SourceImport } from "./useSourceImport";

/** What was recognized in the link or file, and the button that adds it. */
export function SourceReviewPanel({ source, review, products, onShowMods, onShowProfile }: {
  source: SourceImport;
  review: ExternalSourceReview;
  products: ProductSlot[];
  onShowMods: () => void;
  onShowProfile: (profile: ProfileSummary) => void;
}) {
  const { status, download } = source;
  return (
    <div className="source-result">
      <div className="source-origin">
        <CheckCircle2 size={18} />
        <span>
          <strong>{t(review.label)}</strong>
          <small>{review.normalizedUrl}</small>
        </span>
      </div>
      <span className={`readiness ${review.readiness}`}>
        {review.readiness === "ready"
          ? t("Formato reconocido")
          : review.readiness === "translator-required"
            ? source.repository
              ? t("Mod leído")
              : t("Pendiente de leer")
            : t("Todavía no compatible")}
      </span>
      <label className="risk-check">
        <input
          type="checkbox"
          checked={source.riskAccepted}
          disabled={source.downloading}
          onChange={(event) => source.acceptRisk(event.target.checked)}
        />
        {t("Entiendo que es contenido externo no verificado y que lo añado bajo mi responsabilidad.")}
      </label>
      <SourceTarget source={source} review={review} products={products} />
      {!source.repository && !source.imported && <p className="compatibility-gate">
        {!source.riskAccepted
          ? t("Marca la casilla de arriba para poder continuar.")
          : t("Se descargará, se comprobará y se añadirá a tu biblioteca.")}
      </p>}
        {!source.imported && <div className="source-actions">
          <button
            type="button"
            className="primary-button"
            disabled={status.disabled}
            aria-busy={status.busy}
            aria-describedby={status.unsupported ? "source-import-blocked" : undefined}
            onClick={() => void source.add()}
          >
            {status.busy ? (
              <RefreshCw className="spinning" size={16} />
            ) : status.unsupported ? (
              <TriangleAlert size={16} />
            ) : (
              <DownloadCloud size={16} />
            )}
            {status.unsupported && !status.busy
              ? t("Importación no disponible")
              : source.downloading
                ? t("Añadiendo…")
                : source.repository || source.pak ? t("Añadir") : t("Descargar y añadir")}
          </button>
        </div>}
      {source.error && <p className="source-error" role="alert">{explainError(source.error)}</p>}
      {download && (source.repository?.seed
        ? <SeedResult imported={source.importedMods} onShow={onShowProfile} />
        : <SourceResult download={download} imported={source.importedMods} onShowMods={onShowMods} />)}
    </div>
  );
}
