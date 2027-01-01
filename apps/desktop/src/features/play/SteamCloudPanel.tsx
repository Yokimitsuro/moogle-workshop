import { ExternalLink } from "lucide-react";
import { t } from "../../i18n";

/** Steam could mix the saves of a profile with the ones of the player. */
export function SteamCloudPanel({ onOpen }: { onOpen: () => void }) {
  return <section className="steam-cloud">
    <h3>{t("Antes, desactiva Steam Cloud")}</h3>
    <p>{t("Este perfil tiene sus propias partidas, y Steam podría mezclarlas con las tuyas al subirlas a la nube. Las que tienes siguen en tu ordenador.")}</p>
    <ol>
      <li>{t("En tu biblioteca de Steam, haz clic derecho en el juego y elige Propiedades.")}</li>
      <li>{t("En General, desactiva la opción de Steam Cloud.")}</li>
      <li>{t("Vuelve aquí y pulsa Ya está desactivada. Solo te lo pediremos esta vez.")}</li>
    </ol>
    <button type="button" className="secondary-button" onClick={onOpen}>
      <ExternalLink size={16} />{t("Abrir las propiedades en Steam")}</button>
  </section>;
}
