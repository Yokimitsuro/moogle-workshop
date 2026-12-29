import { ArrowLeft, Boxes, FolderOpen, ImagePlus, Package, PackageCheck, Save } from "lucide-react";
import { useEffect, useRef, type ReactNode } from "react";
import { t } from "../../i18n";
import { GameFilter } from "../../shared/GameFilter";
import { explainError } from "../../shared/nativeErrors";
import type { ProductSlot } from "../../types";
import { ImportedProfile } from "../sources/ImportedProfile";
import { FolderReport } from "./FolderReport";
import type { ModCreator, ModResult } from "./useModCreator";

/** How the folder of the mod must be. It depends on the game. */
function folderHelp(game: string): string {
  if (game === "kh3-remind" || game === "kh-0.2-birth-by-sleep") {
    return t("Elige la carpeta donde tienes tus archivos .pak.");
  }
  if (game === "kh-358-2-days-port") {
    return t("Elige la carpeta del mod, la misma que pondrías en la carpeta mods del juego.");
  }
  if (game === "kh-coded") {
    return t("Elige la carpeta que tiene dentro data, fonts, hd, lang o sd con los archivos que cambias.");
  }
  return t("Elige la carpeta del mod. Dentro, cada archivo debe estar en la misma carpeta que en el juego, por ejemplo obj o remastered.");
}

export function CreateModView({ creator, products, onBack, onShowMods }: {
  creator: ModCreator;
  products: ProductSlot[];
  onBack: () => void;
  onShowMods: () => void;
}) {
  const { draft, working, error, result } = creator;
  return (
    <section id="create-mod">
      <div className="section-heading">
        <div>
          <h1>{t("Crear mod")}</h1>
          <p>{t("Convierte los archivos que has cambiado en un mod para compartirlo o probarlo en un perfil.")}</p>
        </div>
        <button className="secondary-button" type="button" onClick={onBack}>
          <ArrowLeft size={16} />
          {t("Volver")}
        </button>
      </div>

      <div className="creator-panel">
        <h2>{t("Tus archivos")}</h2>
        <GameFilter products={products} selected={draft.game} onChange={creator.chooseGame}
          allowAll={false} disabled={working} />
        {draft.game ? <>
          <p>{folderHelp(draft.game)}</p>
          <div className="creator-folder">
            <button className="secondary-button" type="button" disabled={working} onClick={creator.chooseFolder}>
              <FolderOpen size={16} />
              {draft.folder ? t("Cambiar carpeta") : t("Elegir carpeta")}
            </button>
            {draft.folder && <code title={draft.folder}>{draft.folder}</code>}
          </div>
        </> : <p>{t("Primero elige el juego del mod.")}</p>}
        {draft.review && <FolderReport review={draft.review} />}
      </div>

      {!!draft.review?.files.length && <ModForm creator={creator} />}
      {error && <InView><p className="source-error" role="alert">{explainError(error)}</p></InView>}
      {result && <InView><Result result={result} onShowMods={onShowMods} /></InView>}
    </section>
  );
}

/** Scrolls to its contents when they appear, because they can be below the window. */
function InView({ children }: { children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { box.current?.scrollIntoView({ block: "nearest" }); }, []);
  return <div className="creator-outcome" ref={box}>{children}</div>;
}

function ModForm({ creator }: { creator: ModCreator }) {
  const { draft, working, write } = creator;
  return (
    <form className="creator-panel" onSubmit={(event) => {
      event.preventDefault();
      if (creator.ready) creator.saveFile();
    }}>
      <h2>{t("Ficha del mod")}</h2>
      <div className="creator-form">
        <div className="creator-icon">
          {draft.icon ? <img src={draft.icon.image} alt="" /> : <span><Package size={34} aria-hidden="true" /></span>}
          <button className="secondary-button" type="button" disabled={working} onClick={creator.chooseIcon}>
            <ImagePlus size={16} />
            {t("Elegir icono")}
          </button>
          {draft.icon && <button className="secondary-button" type="button" disabled={working}
            onClick={creator.removeIcon}>{t("Quitar icono")}</button>}
        </div>
        <div className="creator-fields">
          <label>
            {t("Nombre")}
            <input value={draft.name} maxLength={80} required disabled={working}
              onChange={(event) => write({ name: event.target.value })} />
          </label>
          <label>
            {t("Autor")}
            <input value={draft.author} maxLength={80} required disabled={working}
              onChange={(event) => write({ author: event.target.value })} />
          </label>
          <label>
            {t("Versión")}
            <input value={draft.version} maxLength={40} required disabled={working} spellCheck={false}
              onChange={(event) => write({ version: event.target.value })} />
          </label>
          <label className="creator-description">
            {t("Descripción (opcional)")}
            <textarea value={draft.description} maxLength={4000} rows={4} disabled={working}
              onChange={(event) => write({ description: event.target.value })} />
          </label>
        </div>
      </div>
      <p>{t("Si publicas otra versión, usa el mismo nombre y el mismo autor, y sube el número.")}</p>
      <div className="creator-actions">
        <button className="primary-button" type="submit" disabled={!creator.ready}>
          <Save size={16} />
          {t("Guardar .khmod")}
        </button>
        <button className="secondary-button" type="button" disabled={!creator.ready} onClick={creator.addToLibrary}>
          <PackageCheck size={16} />
          {t("Añadir a mi biblioteca")}
        </button>
      </div>
    </form>
  );
}

function Result({ result, onShowMods }: { result: ModResult; onShowMods: () => void }) {
  return (
    <div className="quarantine-result" role="status">
      <PackageCheck size={18} />
      {"path" in result ? (
        <div>
          <strong>{t("Mod guardado")}</strong>
          <span>{result.path}</span>
        </div>
      ) : <>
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
