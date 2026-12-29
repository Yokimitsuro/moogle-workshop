import { t } from "../../i18n";
import type { FolderMod } from "../../types";
import { folderModsGame } from "../profiles/folderMods";
import { ModArtwork } from "./ModArtwork";
import { ModGameBadges } from "./ModGameBadges";

export function FolderModDetails({ mod }: { mod: FolderMod }) {
  return <aside className="mod-detail-panel" aria-label={t("Ficha del mod")}>
    <header>
      <ModArtwork source={null} />
      <div><h3>{mod.name}</h3>{mod.author && <p>{mod.author}</p>}</div>
    </header>
    <ModGameBadges games={[folderModsGame]} />
    <p className="mod-description">{mod.description || t("Este mod no incluye descripción.")}</p>
    <div className="mod-source">
      <span>{t("Lo pusiste tú en la carpeta del juego. En cada perfil eliges si se usa.")}</span>
    </div>
  </aside>;
}
