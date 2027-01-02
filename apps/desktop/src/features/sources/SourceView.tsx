import { Boxes, Dices, FolderOpen, Link2, RefreshCw, ShieldCheck, TriangleAlert } from "lucide-react";
import { t } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import type { ProductSlot, ProfileSummary } from "../../types";
import { ImportedProfile } from "./ImportedProfile";
import { SourceReviewPanel } from "./SourceReviewPanel";
import type { SourceImport } from "./useSourceImport";

export function SourceView({ source, products, onShowMods, onShowProfile }: {
  source: SourceImport;
  products: ProductSlot[];
  onShowMods: () => void;
  onShowProfile: (profile: ProfileSummary) => void;
}) {
  // The ones that it needs are added before it.
  const importedMod = source.importedMods.at(-1);
  return (
    <section id="browse">
      <div className="section-heading">
        <div>
          <h1>{t("Añadir mods")}</h1>
          <p>{t("Pega el enlace de un mod o elige un archivo que ya tengas en el ordenador.")}</p>
        </div>
      </div>

      <div className="source-review" id="source-review">
        <form className="source-input-row" onSubmit={(event) => {
          event.preventDefault();
          if (!source.url.trim() || source.working) return;
          source.reviewUrl();
        }}>
          <label>
            <Link2 size={18} aria-hidden="true" />
            <span className="sr-only">{t("Enlace del mod")}</span>
            <input
              value={source.url}
              disabled={source.working}
              spellCheck={false}
              onChange={(event) => source.changeUrl(event.target.value)}
              placeholder={t("https://… o Autor/Repositorio")}
            />
          </label>
          <button
            type="submit"
            className="primary-button"
            disabled={!source.url.trim() || source.working}
          >
            {t("Continuar")}
          </button>
        </form>
        <p className="source-hint">
          {t("Funciona con GitHub y otros repositorios Git, y con archivos .khmod, .pak y de KHPCPatchManager.")}
        </p>
        {source.error && !source.review && (
          <span className="source-error" role="alert">
            {explainError(source.error)}
          </span>
        )}
        {source.review && <SourceReviewPanel source={source} review={source.review} products={products}
          onShowMods={onShowMods} onShowProfile={onShowProfile} />}
        <div className="source-file">
          <span>{t("¿Ya lo tienes descargado?")}</span>
          <button
            className="secondary-button"
            type="button"
            onClick={() => void source.chooseFile()}
            disabled={source.choosingFile || !!source.operation.progress}
          >
            {source.choosingFile ? <RefreshCw className="spinning" size={16} /> : <FolderOpen size={16} />}
            {t("Elegir archivo")}
          </button>
        </div>
        <div className="source-file">
          <span>{t("¿Juegas con Archipelago?")}</span>
          <button
            className="secondary-button"
            type="button"
            onClick={() => void source.chooseFile(true)}
            disabled={source.choosingFile || !!source.operation.progress}
          >
            <Dices size={16} />
            {t("Añadir seed")}
          </button>
        </div>
        {importedMod && !source.download && (
          <div className="quarantine-result" role="status">
            <ShieldCheck size={18} />
            <div>
              <strong>{t("Mod añadido a tu biblioteca")}</strong>
              <span>{importedMod.mod.name}</span>
              <ImportedProfile imported={importedMod} />
            </div>
            <button type="button" className="secondary-button" onClick={onShowMods}>
              <Boxes size={16} />
              {t("Ver en Mis mods")}
            </button>
          </div>
        )}
      </div>

      <p className="external-warning" role="note">
        <TriangleAlert size={18} aria-hidden="true" />
        {t("Estos mods los crea la comunidad y Moogle Workshop no los revisa. Añade solo los que te den confianza.")}
      </p>
    </section>
  );
}
