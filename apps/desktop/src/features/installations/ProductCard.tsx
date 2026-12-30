import { ChevronRight, Download, ExternalLink, FolderOpen, HardDrive, RefreshCw, RotateCcw } from "lucide-react";
import { t } from "../../i18n";
import { gameLabels } from "../../shared/gameLabels";
import { gameStyle } from "../themes/themes";
import { InstallationRow } from "./InstallationRow";
import { checkedInstallations, collectionMark } from "./products";
import type { ProductSlot } from "../../types";

interface ProductCardProps {
  product: ProductSlot;
  busy: boolean;
  /** For the games that are not in the stores. */
  setup?: { opened: boolean; working: boolean; disabled: boolean; onGet: () => void };
  onSelect: () => void;
  onForget: () => void;
  onRestore: (root: string) => void;
  onManage: () => void;
}

export function ProductCard({
  product,
  busy,
  setup,
  onSelect,
  onForget,
  onRestore,
  onManage,
}: ProductCardProps) {
  const installed = checkedInstallations(product);
  const isInstalled = product.installations.length > 0;
  const isValidated = product.installations.some(
    (installation) => installation.validation.state === "validated",
  );
  const games = product.games.map((game) => gameLabels[game] ?? game).join(" · ");
  const canGet = !isInstalled && !!product.download && setup !== undefined;
  return (
    <article className="product-card" style={gameStyle(product.games[0] ?? "")}>
      <div className="game-art">
        <span className="art-number" aria-hidden="true">{collectionMark(product.id)}</span>
      </div>

      <div className="card-body">
        <div className="card-title-row">
          <h3>{product.displayName}</h3>
          <span
            className={
              "state-pill " +
              (isValidated ? "valid" : isInstalled ? "warning" : "empty")
            }
          >
            {isValidated
              ? t("Encontrado")
              : isInstalled
                ? t("Revisar")
                : t("No encontrado")}
          </span>
        </div>

        {games !== product.displayName && <p className="games-list">{games}</p>}

        <div className="installations">
          {product.installations.length ? (
            product.installations.map((installation) => (
              <InstallationRow
                installation={installation}
                onForget={installation.store === "Manual" ? onForget : undefined}
                key={installation.store + "-" + installation.root}
              />
            ))
          ) : (
            <div className="empty-installation">
              <HardDrive size={20} />
              <span>{!canGet
                ? t("Si lo tienes instalado, elige su carpeta.")
                : setup.opened && product.download === "setup"
                  ? t("Sigue los pasos del instalador. Cuando termine, el juego aparecerá aquí.")
                  : t("Si ya lo tienes, elige su carpeta. Si no, consíguelo aquí. Necesitas tu propia copia del juego de Nintendo DS.")}</span>
            </div>
          )}
        </div>

        <div className="card-actions">
          {canGet && (
            <button className="primary-button" type="button" onClick={setup.onGet} disabled={setup.disabled}>
              {setup.working
                ? <RefreshCw className="spinning" size={16} />
                : product.download === "setup" ? <Download size={16} /> : <ExternalLink size={16} />}
              {product.download === "setup" ? t("Instalar") : t("Ir a la descarga")}
            </button>
          )}
          <button
            className="secondary-button"
            type="button"
            onClick={onSelect}
            disabled={busy}
          >
            {busy ? (
              <RefreshCw className="spinning" size={16} />
            ) : (
              <FolderOpen size={16} />
            )}
            {t("Elegir carpeta")}
          </button>
          {installed.map(({ store, root }) => (
            <button className="secondary-button" type="button" disabled={busy} key={root}
              title={root} onClick={() => onRestore(root)}>
              <RotateCcw size={16} />
              {t("Restaurar originales") + (installed.length > 1 ? " · " + store : "")}
            </button>
          ))}
          <button
            className="secondary-button"
            type="button"
            onClick={onManage}
          >
            {t("Ver juegos")}
            <ChevronRight size={16} />
          </button>
        </div>
      </div>
    </article>
  );
}
