import { t } from "../../i18n";
import { gameLabels } from "../../shared/gameLabels";
import type { ProductSlot } from "../../types";
import { gameHintForSource, isLegacyArchiveKind, type ExternalSourceReview } from "./externalSources";
import { GameChoice } from "./GameChoice";
import { OptionChoice } from "./OptionChoice";
import { PakSourceSummary } from "./PakSourceSummary";
import { RepositoryFiles } from "./RepositoryFiles";
import { RepositoryModSummary } from "./RepositoryModSummary";
import { gameQuestion } from "./sourceGames";
import { SeedProfile } from "./SeedProfile";
import type { SourceImport } from "./useSourceImport";

/** The mod that was read and the game it is for. */
export function SourceTarget({ source, review, products }: {
  source: SourceImport;
  review: ExternalSourceReview;
  products: ProductSlot[];
}) {
  const { repository } = source;
  const question = repository && gameQuestion(repository);
  const disabled = source.downloading || source.imported;
  const choice = { chosen: source.games, disabled, onChoose: source.chooseGames };
  return (
    <div className="source-game-panel" aria-live="polite">
      {repository && <RepositoryModSummary key={repository.token} review={repository} options={source.options} />}
      <span className="source-step">{t("Juego de destino")}</span>
      {review.kind === "git-repository" || isLegacyArchiveKind(review.kind) ? (
        repository ? (
          <>
            {question
              ? <GameChoice {...choice} several={question.several}
                  games={question.options ?? products.flatMap((product) => product.games)} />
              : <strong>{gameLabels[repository.detectedGame ?? ""] ?? repository.detectedGame}</strong>}
            {repository.canImport && repository.options.length > 0 && <OptionChoice options={repository.options}
              chosen={source.options} disabled={disabled} onChoose={source.chooseOptions} />}
            {repository.seed && <SeedProfile game={repository.detectedGame} name={source.profileName}
              disabled={disabled} onRename={source.nameProfile} />}
            {repository.disabledOptionalAssets > 0 && <p className="source-game-warning">
              {t("Los recursos opcionales de la colección permanecen desactivados por defecto ({count}).", {
                count: repository.disabledOptionalAssets,
              })}
            </p>}
            {!repository.canImport && <p id="source-import-blocked" className="source-game-warning">{t("Importación bloqueada: este mod requiere funciones todavía no disponibles. No hay ninguna importación en curso. Consulta los detalles de los archivos.")}</p>}
            <RepositoryFiles key={repository.token} review={repository} />
          </>
        ) : (
          <p>{t("El juego se detectará al leer el mod.")}</p>
        )
      ) : review.kind === "unreal-pak" ? (
        <>
          {source.pak && <PakSourceSummary review={source.pak} />}
          <GameChoice {...choice} several={false} games={["kh-0.2-birth-by-sleep", "kh3-remind"]} />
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
