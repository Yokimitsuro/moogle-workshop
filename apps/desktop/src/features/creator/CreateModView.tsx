import { Boxes, FolderOpen, PackageCheck } from "lucide-react";
import { useEffect, useRef, type ReactNode } from "react";
import { t } from "../../i18n";
import { MODS_GUIDE } from "../../shared/branding";
import { GameFilter } from "../../shared/GameFilter";
import { explainError } from "../../shared/nativeErrors";
import type { ProductSlot } from "../../types";
import { ImportedProfile } from "../sources/ImportedProfile";
import { FilesStep } from "./FilesStep";
import { FolderReport } from "./FolderReport";
import { ModForm } from "./ModForm";
import { hasFiles } from "./modDraft";
import { OptionsStep } from "./OptionsStep";
import { ReleaseStep } from "./ReleaseStep";
import type { ModCreator, ModResult } from "./useModCreator";

export function CreateModView({ creator, products, onShowMods }: {
  creator: ModCreator;
  products: ProductSlot[];
  onShowMods: () => void;
}) {
  const { draft, working, error, result } = creator;
  const { review, release } = draft;
  // In a wrong folder, the player must choose another one first.
  const isRightFolder = !!review && (hasFiles(review) || review.unchanged > 0 || review.options.length > 0);
  return (
    <section id="create-mod">
      <div className="section-heading">
        <div>
          <h1>{t("Crear mods")}</h1>
          <p>{t("Cambia los archivos de un juego y conviértelos en un mod para usarlo o compartirlo.")}</p>
        </div>
      </div>

      <div className="creator-panel">
        <h2>{t("Elige el juego")}</h2>
        <GameFilter products={products} selected={draft.game} onChange={creator.chooseGame}
          allowAll={false} disabled={working} />
      </div>

      {draft.game && <div className="creator-panel">
        <h2>{t("Prepara los archivos")}</h2>
        <FilesStep creator={creator} />
        {review && <FolderReport review={review} />}
      </div>}

      {isRightFolder && <OptionsStep creator={creator} options={review.options} />}
      {!!release?.files.length && <ReleaseStep creator={creator} release={release} />}
      {(hasFiles(review) || !!release?.files.length) && <ModForm creator={creator} />}
      {error && <InView><p className="source-error" role="alert">{explainError(error)}</p></InView>}
      {result && <InView>
        <Result result={result} onOpenFolder={creator.openFolder} onShowMods={onShowMods} />
        {result.kind === "folder" && result.hasRelease && <ReleaseSteps />}
        {result.kind === "folder" && result.repository && <RepositorySteps repository={result.repository} />}
      </InView>}
    </section>
  );
}

/** Scrolls to its contents when they appear, because they can be below the window. */
function InView({ children }: { children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { box.current?.scrollIntoView({ block: "nearest" }); }, []);
  return <div className="creator-outcome" ref={box}>{children}</div>;
}

/** What to do with a mod that is too large for a repository. */
function ReleaseSteps() {
  return <div className="creator-release">
    <p>{t("Este mod es demasiado grande para subirlo entero a un repositorio de GitHub, así que está en dos carpetas:")}</p>
    <ol className="creator-steps">
      <li>{t("Sube a tu repositorio lo que hay en {folder}.", { folder: "repository" })}</li>
      <li>{t("Crea una Release en ese repositorio y ponle todos los ZIP de {folder}, sin cambiarles el nombre.", { folder: "release" })}</li>
    </ol>
    <p><a href={MODS_GUIDE + "#large-files"} target="_blank" rel="noopener noreferrer">{t("Cómo se publica, paso a paso (en inglés)")}</a></p>
  </div>;
}

/** What to do with the `mod.yml` of a mod whose files are already in a release. */
function RepositorySteps({ repository }: { repository: string }) {
  return <div className="creator-release">
    <ol className="creator-steps">
      <li>{t("Sube a {repository} lo que hay en esa carpeta. La Release se queda como está.", { repository })}</li>
      <li>{t("Para probarlo, pega la dirección del repositorio en «Añadir mods».")}</li>
    </ol>
    <p>{t("Cuando publiques otra Release, deja los mismos nombres de archivo.")}</p>
  </div>;
}

function Result({ result, onOpenFolder, onShowMods }: {
  result: ModResult;
  onOpenFolder: (folder: string) => void;
  onShowMods: () => void;
}) {
  return (
    <div className="quarantine-result" role="status">
      <PackageCheck size={18} />
      {result.kind !== "library" ? <>
        <div>
          <strong>{t("Mod guardado")}</strong>
          <span>{result.path}</span>
        </div>
        {result.kind === "folder" && <button type="button" className="secondary-button"
          onClick={() => onOpenFolder(result.path)}>
          <FolderOpen size={16} />
          {t("Abrir carpeta")}
        </button>}
      </> : <>
        <div>
          <strong>{t("Mod añadido a tu biblioteca")}</strong>
          <span>{result.imported.mod.name}</span>
          <ImportedProfile imported={result.imported} />
        </div>
        <button type="button" className="secondary-button" onClick={onShowMods}>
          <Boxes size={16} />
          {t("Ver en Mis mods")}
        </button>
      </>}
    </div>
  );
}
