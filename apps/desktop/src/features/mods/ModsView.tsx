import { Compass, Download, FileArchive, Heart, PackagePlus, RefreshCw } from "lucide-react";
import { t } from "../../i18n";
import { FavoriteButton } from "../../shared/FavoriteButton";
import { putFirst, useFavorites } from "../../shared/favorites";
import { GameFilter } from "../../shared/GameFilter";
import { folderModKey, folderModsGame } from "../profiles/folderMods";
import type { ModProfiles } from "../profiles/useModProfiles";
import type { FolderMod, ModSummary, ProductSlot } from "../../types";
import { FolderModDetails } from "./FolderModDetails";
import { FolderModRow } from "./FolderModRow";
import { modsForGame } from "./gameScope";
import { ModDetailPanel } from "./ModDetailPanel";
import { ModRow } from "./ModRow";
import { isSameVersion } from "./modVersions";
import type { ModUpdates } from "./useModUpdates";

/** `key` is the one of `focusedMod`. `favorite` stays the same after an update. */
type Row = { key: string; favorite: string }
  & ({ mod: ModSummary; folder?: undefined } | { mod?: undefined; folder: FolderMod });

export function ModsView({
  products, melonMixGames, profiles, updates, folderMods, locked, selectedGame, onSelectGame, onlyFavorites, onOnlyFavorites,
  focusedMod, onFocusMod, onAddMods, onOpenCatalog, onShowProfiles,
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
  onlyFavorites: boolean;
  onOnlyFavorites: (only: boolean) => void;
  /** `id@version`, or the key of its folder, of the mod whose details are shown. */
  focusedMod: string | null;
  onFocusMod: (key: string) => void;
  onAddMods: () => void;
  onOpenCatalog: (gameId: string) => void;
  onShowProfiles: (gameId: string) => void;
}) {
  const favorites = useFavorites("mods");
  const all: Row[] = [
    ...modsForGame(profiles.mods, selectedGame).map((mod) => ({ key: mod.id + "@" + mod.version, favorite: mod.id, mod })),
    ...(["all", folderModsGame].includes(selectedGame) ? folderMods : []).map((folder) => {
      const key = folderModKey(folder.folder);
      return { key, favorite: key, folder };
    }),
  ];
  const hasMods = profiles.mods.length + folderMods.length > 0;
  const marked = all.filter((row) => favorites.isFavorite(row.favorite));
  const rows = onlyFavorites ? marked : putFirst(all, (row) => marked.includes(row));
  const detail = rows.find((row) => row.key === focusedMod)
    // The version changes when the mod is updated.
    ?? rows.find(({ mod }) => mod && focusedMod?.startsWith(mod.id + "@")) ?? rows[0];
  return (
    <section id="mods">
      <div className="section-heading">
        <div>
          <h1>{t("Mis mods")}</h1>
          <p>{t("Añade un mod a un perfil para usarlo al jugar.")}</p>
        </div>
        <div className="heading-actions">
          {profiles.mods.length > 0 && <button className="secondary-button" type="button"
            disabled={updates.checking || updates.busy} onClick={() => void updates.check()}>
            <RefreshCw className={updates.checking ? "spinning" : ""} size={16} />
            {updates.checking ? t("Buscando…") : t("Buscar actualizaciones")}
          </button>}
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

      {updates.notice && <p className="operation-notice" role="status">{updates.notice}</p>}

      <GameFilter products={products} extraGames={melonMixGames}
        selected={selectedGame} onChange={onSelectGame}>
        {hasMods && <button type="button" aria-pressed={onlyFavorites} onClick={() => onOnlyFavorites(!onlyFavorites)}>
          <Heart size={14} aria-hidden="true" />{t("Favoritos")} <small>{marked.length}</small>
        </button>}
      </GameFilter>
      {detail ? (
        <div className="mods-browser">
        <div className="mod-list">
          {rows.map((row) => {
            const { key, favorite, mod, folder } = row;
            const line = {
              selected: row === detail,
              onSelect: () => onFocusMod(key),
              favorite: <FavoriteButton name={(mod ?? folder).name} marked={favorites.isFavorite(favorite)}
                onToggle={() => favorites.toggle(favorite)} />,
            };
            return mod ? <ModRow {...line}
              key={mod.path}
              mod={mod}
              busy={locked}
              update={updates.outdated.includes(mod) ? {
                running: !!updates.updating && isSameVersion(updates.updating, mod),
                disabled: updates.busy,
                start: () => void updates.update([mod]),
              } : undefined}
              onAssign={() => void profiles.openModAction("assign", mod)}
              onRemove={() => void profiles.openModAction("remove", mod)}
            /> : <FolderModRow {...line}
              key={key}
              mod={folder}
              onShowProfiles={() => onShowProfiles(folderModsGame)}
            />;
          })}
        </div>
        {detail.mod
          ? <ModDetailPanel key={JSON.stringify([detail.key, detail.mod.path])} mod={detail.mod} />
          : <FolderModDetails mod={detail.folder} />}
        </div>
      ) : all.length > 0 ? (
        <div className="empty-state">
          <Heart size={34} aria-hidden="true" />
          <strong>{selectedGame === "all" ? t("Aún no tienes favoritos") : t("No tienes favoritos para este juego")}</strong>
          <p>{t("Pulsa el corazón de un mod para tenerlo siempre a mano.")}</p>
        </div>
      ) : (
        <div className="empty-state">
          <FileArchive size={34} aria-hidden="true" />
          <strong>{selectedGame === "all" ? t("Aún no tienes mods") : t("No tienes mods para este juego")}</strong>
          <p>
            {t("Busca uno en el catálogo, pega su enlace o elige un archivo que ya tengas en el ordenador.")}
          </p>
          <div className="heading-actions">
            <button className="secondary-button" type="button" onClick={() => onOpenCatalog(selectedGame)}>
              <Compass size={16} />
              {t("Ver el catálogo")}
            </button>
            <button className="primary-button" type="button" onClick={onAddMods}>
              <PackagePlus size={16} />
              {t("Añadir mods")}
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
