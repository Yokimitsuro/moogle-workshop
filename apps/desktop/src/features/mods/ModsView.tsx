import { Compass, Download, FileArchive, PackagePlus } from "lucide-react";
import { t } from "../../i18n";
import { GameFilter } from "../../shared/GameFilter";
import { canInstallMods } from "../installations/products";
import { KH_RECODED_GAME_ID } from "../khmelonmix/khMelonMixGames";
import { folderModKey, folderModsGame } from "../profiles/folderMods";
import type { ModProfiles } from "../profiles/useModProfiles";
import type { FolderMod, ProductSlot } from "../../types";
import { FolderModDetails } from "./FolderModDetails";
import { FolderModRow } from "./FolderModRow";
import { modsForGame } from "./gameScope";
import { ModDetailPanel } from "./ModDetailPanel";
import { ModRow } from "./ModRow";
import { isSameVersion } from "./modVersions";
import type { ModUpdates } from "./useModUpdates";

export function ModsView({
  products, melonMixGames, profiles, updates, folderMods, locked, selectedGame, onSelectGame, focusedMod, onFocusMod,
  onAddMods, onOpenCatalog, onShowProfiles,
}: {
  products: ProductSlot[];
  melonMixGames: string[];
  profiles: ModProfiles;
  updates: ModUpdates;
  /** The ones that the player put in the folder of a game. */
  folderMods: FolderMod[];
  locked: boolean;
  selectedGame: string;
  onSelectGame: (gameId: string) => void;
  /** `id@version`, or the key of its folder, of the mod whose details are shown. */
  focusedMod: string | null;
  onFocusMod: (key: string) => void;
  onAddMods: () => void;
  onOpenCatalog: (gameId: string) => void;
  onShowProfiles: (gameId: string) => void;
}) {
  const isRecoded = selectedGame === KH_RECODED_GAME_ID;
  const visibleMods = modsForGame(profiles.mods, selectedGame);
  const visibleFolderMods = ["all", folderModsGame].includes(selectedGame) ? folderMods : [];
  const folderMod = visibleFolderMods.find((mod) => focusedMod === folderModKey(mod.folder))
    ?? (visibleMods.length ? undefined : visibleFolderMods[0]);
  const detailMod = folderMod ? undefined
    : visibleMods.find((mod) => focusedMod === mod.id + "@" + mod.version)
      // The version changes when the mod is updated.
      ?? visibleMods.find((mod) => focusedMod?.startsWith(mod.id + "@")) ?? visibleMods[0];
  return (
    <section id="mods">
      <div className="section-heading">
        <div>
          <h1>{t("Mis mods")}</h1>
          <p>{t("Añade un mod a un perfil para usarlo al jugar.")}</p>
        </div>
        <div className="heading-actions">
          {updates.outdated.length > 1 && <button className="secondary-button" type="button"
            disabled={locked || updates.busy} onClick={() => void updates.update(updates.outdated)}>
            <Download size={16} />
            {t("Actualizar todos ({count})", { count: updates.outdated.length })}
          </button>}
          <button className="primary-button" type="button" onClick={onAddMods}>
            <PackagePlus size={16} />
            {t("Añadir mods")}
          </button>
        </div>
      </div>

      <GameFilter products={products} extraGames={melonMixGames}
        selected={selectedGame} onChange={onSelectGame} />
      {visibleMods.length || visibleFolderMods.length ? (
        <div className="mods-browser">
        <div className="mod-list">
          {visibleMods.map((mod) => (
            <ModRow
              key={mod.path}
              mod={mod}
              selected={mod === detailMod}
              onSelect={() => onFocusMod(mod.id + "@" + mod.version)}
              busy={locked}
              update={updates.outdated.includes(mod) ? {
                running: !!updates.updating && isSameVersion(updates.updating, mod),
                disabled: updates.busy,
                start: () => void updates.update([mod]),
              } : undefined}
              onAssign={() => void profiles.openModAction("assign", mod)}
              onRemove={() => void profiles.openModAction("remove", mod)}
            />
          ))}
          {visibleFolderMods.map((mod) => (
            <FolderModRow
              key={folderModKey(mod.folder)}
              mod={mod}
              selected={mod === folderMod}
              onSelect={() => onFocusMod(folderModKey(mod.folder))}
              onShowProfiles={() => onShowProfiles(folderModsGame)}
            />
          ))}
        </div>
        {folderMod ? <FolderModDetails mod={folderMod} /> : <ModDetailPanel key={detailMod && JSON.stringify([detailMod.id, detailMod.version, detailMod.path])} mod={detailMod} />}
        </div>
      ) : (
        <div className="empty-state">
          <FileArchive size={34} aria-hidden="true" />
          <strong>{isRecoded
            ? t("Los mods de este juego llegarán más adelante.")
            : !canInstallMods(selectedGame) ? t("Todavía no se pueden instalar mods en este juego.")
            : selectedGame === "all" ? t("Aún no tienes mods") : t("No tienes mods para este juego")}</strong>
          <p>
            {isRecoded
              ? t("Puedes crear y elegir perfiles ahora; la instalación de mods se añadirá en una versión futura.")
              : !canInstallMods(selectedGame)
              ? t("Los mods de este juego traen su propio instalador. Búscalos en el catálogo y sigue las instrucciones de su página.")
              : t("Busca uno en el catálogo, pega su enlace o elige un archivo que ya tengas en el ordenador.")}
          </p>
          {!isRecoded && <div className="heading-actions">
            <button className="secondary-button" type="button" onClick={() => onOpenCatalog(selectedGame)}>
              <Compass size={16} />
              {t("Ver el catálogo")}
            </button>
            {canInstallMods(selectedGame) && <button className="primary-button" type="button" onClick={onAddMods}>
              <PackagePlus size={16} />
              {t("Añadir mods")}
            </button>}
          </div>}
        </div>
      )}
    </section>
  );
}
