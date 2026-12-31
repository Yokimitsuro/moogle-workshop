import { t } from "../../i18n";
import { gameTags } from "./catalogFilters";

const GUIDE = "https://github.com/Yokimitsuro/moogle-workshop/blob/main/docs/making-mods.md#large-files";

/** How the author of a mod gets it into the catalog. */
export function PublishingHelp() {
  const example = (game: string, file: string) => `title: ${t("Mi mod")}\ngame: ${game}\ndownload: ${file}`;
  const withParts = `download:\n- Voices.zip\n- file: Opening.zip\n  option: ${t("Canción inicial")}\n- file: Ending.zip\n  option: ${t("Canción final")}`;
  const song = (file: string, option: string) => `- file: ${file}\n  option: ${option}\n  group: ${t("Canción inicial")}`;
  const withGroup = `download:\n${song("Spanish.zip", t("En español"))}\n${song("Japanese.zip", t("En japonés"))}`;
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
        <figure>
          <figcaption>{t("Con partes opcionales. Se pregunta cuáles quiere a quien añade el mod:")}</figcaption>
          <pre>{withParts}</pre>
        </figure>
        <figure>
          <figcaption>{t("Las partes con el mismo group se excluyen: se elige una, o ninguna.")}</figcaption>
          <pre>{withGroup}</pre>
        </figure>
        <figure>
          <figcaption>{t("Si no funciona sin otro mod de GitHub. Se pregunta si añadir los dos:")}</figcaption>
          <pre>{"dependencies:\n- name: author/other-mod"}</pre>
        </figure>
      </div>
      <p>{t("El ZIP lleva las mismas carpetas que pondrías en el juego. Cada vez que cambies los archivos, publica otra Release: así avisamos a quien ya tiene el mod.")}</p>
      <p><a href={GUIDE} target="_blank" rel="noopener noreferrer">{t("Más ejemplos en la guía (en inglés)")}</a></p>
    </div>
  </details>;
}
