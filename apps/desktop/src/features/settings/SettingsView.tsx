import { CircleAlert, RefreshCw } from "lucide-react";
import { t } from "../../i18n";
import { ProductCard } from "../installations/ProductCard";
import type { Installations } from "../installations/useInstallations";
import { KhMelonMixPanel } from "../khmelonmix/KhMelonMixPanel";
import type { KhMelonMix } from "../khmelonmix/useKhMelonMix";
import type { PcProductId } from "../../types";
import { ApprovedCode } from "./ApprovedCode";
import { LanguagePanel } from "./LanguagePanel";
import { ThemePanel } from "./ThemePanel";

export function SettingsView({ installations, melonMix, onRestore, onShowGames }: {
  installations: Installations;
  melonMix: KhMelonMix;
  onRestore: (root: string) => void;
  onShowGames: (product: PcProductId) => void;
}) {
  const { products, warnings, known, loading, refresh } = installations;
  return (
    <>
      <div className="section-heading">
        <h1>{t("Ajustes")}</h1>
      </div>
      <ThemePanel />
      <LanguagePanel />
      <ApprovedCode />
      <div className="section-heading settings-heading">
        <div>
          <h2>{t("Tus juegos")}</h2>
          <p>{t("Los de Steam y Epic se encuentran solos. Si falta alguno, elige su carpeta.")}</p>
        </div>
        <button
          className="secondary-button"
          type="button"
          onClick={() => void refresh()}
          disabled={loading}
        >
          <RefreshCw className={loading ? "spinning" : ""} size={16} />
          {t("Detectar de nuevo")}
        </button>
      </div>

      <section className="product-grid" aria-busy={loading}>
        {loading && !known
          ? Array.from({ length: 4 }, (_, index) => (
              <div className="product-card skeleton-card" key={index}>
                <div className="skeleton art-skeleton" />
                <div className="skeleton line wide" />
                <div className="skeleton line" />
                <div className="skeleton panel-skeleton" />
              </div>
            ))
          : products.map((product) => (
              <ProductCard
                key={product.id}
                product={product}
                busy={installations.busyProduct === product.id}
                onSelect={() => void installations.chooseFolder(product)}
                onForget={() => installations.forgetFolder(product)}
                onRestore={onRestore}
                onManage={() => onShowGames(product.id)}
              />
            ))}
      </section>
      <KhMelonMixPanel root={melonMix.root} onStatusChange={melonMix.setStatus} />

      {warnings.length > 0 && (
        <details className="warning-panel">
          <summary>
            <CircleAlert size={17} />
            {warnings.length} {t("avisos de detección")}
          </summary>
          <ul>
            {warnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}
