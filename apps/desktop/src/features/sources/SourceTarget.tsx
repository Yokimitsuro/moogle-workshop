import { t } from "../../i18n";
import { GameFilter } from "../../shared/GameFilter";
import { gameLabels } from "../../shared/gameLabels";
import type { ProductSlot } from "../../types";
import { gameHintForSource, isLegacyArchiveKind, type ExternalSourceReview } from "./externalSources";
import { PakSourceSummary } from "./PakSourceSummary";
import { RepositoryFiles } from "./RepositoryFiles";
import { RepositoryModSummary } from "./RepositoryModSummary";
import type { SourceImport } from "./useSourceImport";

/** The mod that was read and the game it is for. */
export function SourceTarget({ source, review, products }: {
  source: SourceImport;
  review: ExternalSourceReview;
  products: ProductSlot[];
}) {
  const { repository } = source;
  return (
    <div className="source-game-panel" aria-live="polite">
      {repository && <RepositoryModSummary key={repository.token} review={repository} />}
      <span className="source-step">{t("Juego de destino")}</span>
      {review.kind === "git-repository" || isLegacyArchiveKind(review.kind) ? (
        repository ? (
          <>
            {repository.detectedGame ? (
              [...repository.otherGames, repository.detectedGame].map((game) => (
                <strong key={game}>{gameLabels[game] ?? game}</strong>
              ))
            ) : (
              <>
                <p>{repository.isCollection
                  ? t("Elige qué juego de la colección quieres importar. Solo se incluirán sus archivos.")
                  : t("Elige el juego de este mod.")}</p>
                <GameFilter
                  products={products}
                  gameIds={repository.isCollection ? repository.importableGames : undefined}
                  selected={source.game}
                  onChange={source.chooseGame}
                  allowAll={false}
                  disabled={source.downloading}
                />
                {source.game && <p>{t("Elegido por ti:")} {gameLabels[source.game] ?? source.game}</p>}
                {repository.disabledOptionalAssets > 0 && <p className="source-game-warning">
                  {t("Los recursos opcionales de la colección permanecen desactivados por defecto ({count}).", {
                    count: repository.disabledOptionalAssets,
                  })}
                </p>}
              </>
            )}
            {!repository.canImport && <p id="source-import-blocked" className="source-game-warning">{t("Importación bloqueada: este mod requiere funciones todavía no disponibles. No hay ninguna importación en curso. Consulta los detalles de los archivos.")}</p>}
            <RepositoryFiles key={repository.token} review={repository} />
          </>
        ) : (
          <p>{t("El juego se detectará al leer el mod.")}</p>
        )
      ) : review.kind === "unreal-pak" ? (
        <>
          {source.pak && <PakSourceSummary review={source.pak} />}
          <p>{t("Elige el juego de este mod.")}</p>
          <GameFilter
            products={products}
            gameIds={["kh-0.2-birth-by-sleep", "kh3-remind"]}
            selected={source.game}
            onChange={source.chooseGame}
            allowAll={false}
            disabled={source.downloading}
          />
          {source.game && <p>{t("Elegido por ti:")} {gameLabels[source.game] ?? source.game}</p>}
        </>
      ) : (
        <p>
          {gameHintForSource(review.kind)
            ? t("Destino indicado por el formato: ") + (gameLabels[gameHintForSource(review.kind)!] ?? "") + t(". El contenido todavía debe verificarse.")
            : t("El juego se leerá de las variantes de khmod.toml al descargar y verificar el paquete.")}
        </p>
      )}
    </div>
  );
}
