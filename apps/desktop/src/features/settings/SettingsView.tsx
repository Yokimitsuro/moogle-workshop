import { CircleAlert, RefreshCw } from "lucide-react";
import { t } from "../../i18n";
import { ProductCard } from "../installations/ProductCard";
import type { Installations } from "../installations/useInstallations";
import type { PortSetup } from "../installations/usePortSetup";
import { KhMelonMixPanel } from "../khmelonmix/KhMelonMixPanel";
import type { KhMelonMix } from "../khmelonmix/useKhMelonMix";
import type { ImportOperationRunner } from "../sources/importOperation";
import type { PcProductId } from "../../types";
import type { ClientUpdate } from "../updates/useClientUpdate";
import { ApprovedCode } from "./ApprovedCode";
import { LanguagePanel } from "./LanguagePanel";
import { SavesFolderPanel } from "./SavesFolderPanel";
import { StorageFolderPanel } from "./StorageFolderPanel";
import { ThemePanel } from "./ThemePanel";
import { UpdatePanel } from "./UpdatePanel";

export function SettingsView({ update, onShowNews, installations, portSetup, melonMix, working, runOperation, onModsMoved, onToolsMoved, onError, onRestore, onShowGames }: {
  update: ClientUpdate;
  onShowNews: () => void;
  installations: Installations;
  portSetup: PortSetup;
  melonMix: KhMelonMix;
  /** A mod or a tool is changing, or a game is starting. */
  working: boolean;
  runOperation: ImportOperationRunner;
  onModsMoved: () => void;
  onToolsMoved: () => void;
  onError: (message: string) => void;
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
      <UpdatePanel update={update} onShowNews={onShowNews} />
      <ApprovedCode />
      <StorageFolderPanel things="mods" run={runOperation} disabled={working} onMoved={onModsMoved} onError={onError} />
      <StorageFolderPanel things="tools" run={runOperation} disabled={working} onMoved={onToolsMoved} onError={onError} />
      <SavesFolderPanel />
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
                setup={{
                  opened: portSetup.opened === product.id,
                  working: portSetup.working === product.id,
                  disabled: working || portSetup.working !== null,
                  onGet: () => void portSetup.get(product),
                }}
                onSelect={() => void installations.chooseFolder(product)}
                onForget={() => installations.forgetFolder(product)}
                onRestore={onRestore}
                onManage={() => onShowGames(product.id)}
              />
            ))}
      </section>
      <KhMelonMixPanel tool={melonMix} />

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
