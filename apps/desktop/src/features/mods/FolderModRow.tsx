import { SlidersHorizontal } from "lucide-react";
import type { ReactNode } from "react";
import { t } from "../../i18n";
import type { FolderMod } from "../../types";
import { folderModsGame } from "../profiles/folderMods";
import { searchTargetKey } from "../search/localSearch";
import { ModArtwork } from "./ModArtwork";
import { ModGameBadges } from "./ModGameBadges";

/** A mod that the player put in the folder of the game. It is not ours, so it cannot be removed. */
export function FolderModRow({ mod, selected, favorite, onSelect, onShowProfiles }: {
  mod: FolderMod;
  selected: boolean;
  /** The button to mark it. */
  favorite: ReactNode;
  onSelect: () => void;
  onShowProfiles: () => void;
}) {
  return (
    <article className={"mod-row " + (selected ? "selected" : "")} onMouseEnter={onSelect} onFocusCapture={onSelect}
      data-search-target={searchTargetKey({ kind: "folder-mod", folder: mod.folder })}>
      <button className="mod-select" type="button" onClick={onSelect}
        aria-label={t("Ver detalles de {name}", { name: mod.name })} aria-pressed={selected}>
        <ModArtwork source={null} />
        <div className="mod-main">
          <strong className="mod-title">{mod.name}</strong>
          <p>{mod.author ?? t("En la carpeta del juego")}</p>
          <ModGameBadges games={[folderModsGame]} />
          <p className="mod-description-excerpt">{mod.description}</p>
        </div>
      </button>
      <button className="secondary-button" type="button" onClick={onShowProfiles}>
        <SlidersHorizontal size={15} />
        {t("Ver en perfiles")}
      </button>
      {favorite}
    </article>
  );
}
