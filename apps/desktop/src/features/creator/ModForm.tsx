import { FolderDown, ImagePlus, PackageCheck, Save } from "lucide-react";
import { t } from "../../i18n";
import { DefaultModIcon } from "../../shared/DefaultModIcon";
import { RequiredMods } from "./RequiredMods";
import type { ModCreator } from "./useModCreator";

/** The name, the author and the picture of the mod, and the buttons that make it. */
export function ModForm({ creator }: { creator: ModCreator }) {
  const { draft, working, write } = creator;
  const isPublished = draft.release !== null;
  return (
    <form className="creator-panel" onSubmit={(event) => {
      event.preventDefault();
      if (creator.ready) (isPublished ? creator.saveFolder : creator.saveFile)();
    }}>
      <h2>{t("Ficha del mod")}</h2>
      <div className="creator-form">
        <div className="creator-icon">
          {draft.icon ? <img src={draft.icon.image} alt="" /> : <DefaultModIcon />}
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
          {!isPublished && <label>
            {t("Versión")}
            <input value={draft.version} maxLength={40} required disabled={working} spellCheck={false}
              onChange={(event) => write({ version: event.target.value })} />
          </label>}
          <label className="creator-description">
            {t("Descripción (opcional)")}
            <textarea value={draft.description} maxLength={4000} rows={4} disabled={working}
              onChange={(event) => write({ description: event.target.value })} />
          </label>
          <RequiredMods mods={draft.needs} disabled={working} onChange={(needs) => creator.choose({ needs })} />
        </div>
      </div>
      {isPublished ? <ReleaseActions creator={creator} /> : <FileActions creator={creator} />}
    </form>
  );
}

/** The files are already published, so only the `mod.yml` is missing. */
function ReleaseActions({ creator }: { creator: ModCreator }) {
  return <>
    <p>{t("Te preparamos una carpeta con el mod.yml y el icono. Es lo único que falta en tu repositorio.")}</p>
    <div className="creator-actions">
      <button className="primary-button" type="submit" disabled={!creator.ready}>
        <FolderDown size={16} />
        {t("Crear carpeta con mod.yml")}
      </button>
    </div>
  </>;
}

function FileActions({ creator }: { creator: ModCreator }) {
  return <>
    <p>{t("Si publicas otra versión, usa el mismo nombre y el mismo autor, y sube el número.")}</p>
    <p>{t("El .khmod es un solo archivo para compartir. La carpeta con mod.yml sirve para subir el mod a GitHub o cambiarlo a mano, y no guarda la versión.")}</p>
    <div className="creator-actions">
      <button className="primary-button" type="submit" disabled={!creator.ready}>
        <Save size={16} />
        {t("Guardar .khmod")}
      </button>
      <button className="secondary-button" type="button" disabled={!creator.ready} onClick={creator.saveFolder}>
        <FolderDown size={16} />
        {t("Crear carpeta con mod.yml")}
      </button>
      <button className="secondary-button" type="button" disabled={!creator.ready} onClick={creator.addToLibrary}>
        <PackageCheck size={16} />
        {t("Añadir a mi biblioteca")}
      </button>
    </div>
  </>;
}
