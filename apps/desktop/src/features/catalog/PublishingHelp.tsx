import { t } from "../../i18n";
import { gameTags } from "./catalogFilters";

const GUIDE = "https://github.com/Yokimitsuro/moogle-workshop/blob/main/docs/making-mods.md#large-files";

/** How the author of a mod gets it into the catalog. */
export function PublishingHelp() {
  const example = (game: string, file: string) => `title: ${t("Mi mod")}\ngame: ${game}\ndownload: ${file}`;
  return <details className="catalog-help">
    <summary>{t("¿Quieres que tu mod salga aquí?")}</summary>
    <div>
      <p>{t("Añade a tu repositorio de GitHub la etiqueta moogle-workshop y la de su juego.")}</p>
      <p>{t("Etiquetas de los juegos: {tags}.", { tags: gameTags })}</p>
      <p>{t("Con un mod.yml se puede añadir desde aquí; sin él, sale con un enlace a su página. Con un icon.png tendrá imagen.")}</p>
      <h2>{t("Si tu mod ocupa mucho")}</h2>
      <p>{t("GitHub no deja subir a un repositorio archivos de más de 100 MB. Ponlos en una Release (hasta 2 GB cada uno) y escribe su nombre en el mod.yml. Se descargan al pulsar Añadir.")}</p>
      <div className="catalog-examples">
        <figure>
          <figcaption>{t("KH III y 0.2, con un .pak:")}</figcaption>
          <pre>{example("kh3", "MyMod.pak")}</pre>
        </figure>
        <figure>
          <figcaption>{t("358/2 Days, coded y Melody of Memory, con un .zip:")}</figcaption>
          <pre>{example("khdays", "MyMod.zip")}</pre>
        </figure>
      </div>
      <p>{t("El ZIP lleva las mismas carpetas que pondrías en el juego. Cada vez que cambies los archivos, publica otra Release: así avisamos a quien ya tiene el mod.")}</p>
      <p><a href={GUIDE} target="_blank" rel="noopener noreferrer">{t("Más ejemplos en la guía (en inglés)")}</a></p>
    </div>
  </details>;
}
