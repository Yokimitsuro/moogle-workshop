import { Plus, SlidersHorizontal } from "lucide-react";
import { t } from "../../i18n";
import {
  activateModProfile,
  deleteModProfile,
  moveProfileMod,
  renameModProfile,
  setProfileFolderModEnabled,
  setProfileInstallation,
  setProfileModEnabled,
  setProfileModOptionEnabled,
  setProfileOwnSaves,
  unassignModFromProfile,
} from "../../api/profiles";
import { GameFilter } from "../../shared/GameFilter";
import { profileInstallation } from "../installations/products";
import { isKhMelonMixGame, khMelonMixProduct } from "../khmelonmix/khMelonMixGames";
import type { GameLaunch } from "../play/useGameLaunch";
import type { FolderMod, ProductSlot, ProfileProduct, ProfileSummary } from "../../types";
import { folderModsIn } from "./folderMods";
import { profilesForGame } from "./gameProfiles";
import { InstallationChoice } from "./InstallationChoice";
import { ProfileCard } from "./ProfileCard";
import type { ModProfiles } from "./useModProfiles";

export function ProfilesView({
  products, melonMixGames, profiles, folderMods, launch, selectedGame, onSelectGame, choosingGame, onChoosingGame,
}: {
  products: ProductSlot[];
  melonMixGames: string[];
  profiles: ModProfiles;
  /** The mods that the player put in each game folder. */
  folderMods: Record<string, FolderMod[]>;
  launch: GameLaunch;
  selectedGame: string;
  onSelectGame: (gameId: string) => void;
  /** Creating a profile asks for its game first when none is selected. */
  choosingGame: boolean;
  onChoosingGame: (choosing: boolean) => void;
}) {
  const choices: ProfileProduct[] = [...products, ...(melonMixGames.length ? [khMelonMixProduct] : [])];
  const selectedProduct = choices.find((product) => product.games.includes(selectedGame));
  const visibleProfiles = profiles.all.filter(
    (profile) => selectedGame === "all" || profile.gameId === selectedGame,
  );

  const productOf = (profile: ProfileSummary) => products.find((product) =>
    profilesForGame([profile], product, profile.gameId ?? "").length > 0);

  function create(gameId: string) {
    const product = choices.find((item) => item.games.includes(gameId));
    if (!product) return;
    onChoosingGame(false);
    onSelectGame(gameId);
    void profiles.create(product, gameId);
  }

  return (
    <section id="profiles">
      <div className="section-heading">
        <div>
          <h1>{t("Perfiles")}</h1>
          <p>{t("Un perfil guarda qué mods usas en un juego. Puedes tener varios y elegir uno antes de jugar.")}</p>
        </div>
        <button
          className="primary-button"
          type="button"
          aria-expanded={selectedProduct ? undefined : choosingGame}
          disabled={launch.locked || !choices.length}
          onClick={() => selectedProduct ? create(selectedGame) : onChoosingGame(!choosingGame)}
        >
          <Plus size={16} />
          {t("Crear perfil")}
        </button>
      </div>

      {choosingGame && !selectedProduct && <div className="profile-game-choice">
        <strong>{t("¿Para qué juego es el perfil?")}</strong>
        <GameFilter products={products} extraGames={melonMixGames} selected=""
          onChange={create} allowAll={false} disabled={profiles.busy} />
      </div>}

      {(!choosingGame || selectedProduct) && <GameFilter products={products} extraGames={melonMixGames}
        selected={selectedGame} onChange={onSelectGame} />}
      {visibleProfiles.length ? (
        <div className="profile-grid">
          {visibleProfiles.map((profile) => {
            const product = productOf(profile);
            const installation = product && profileInstallation(product, profile);
            return <ProfileCard
              key={profile.id}
              profile={profile}
              packages={profiles.mods}
              folderMods={folderModsIn(profile, folderMods[installation?.root ?? ""] ?? [])}
              active={choices.some((product) =>
                profiles.forGame(product, profile.gameId ?? "")?.id === profile.id)}
              onAddMods={() => {
                profiles.openPicker(profile.id);
                void profiles.change(() => activateModProfile(profile.id));
              }}
              busy={launch.locked}
              launching={launch.launchingGame === profile.gameId}
              canPlay={isKhMelonMixGame(profile.gameId)
                ? melonMixGames.includes(profile.gameId ?? "")
                : !!installation}
              installationChoice={product && <InstallationChoice product={product} profile={profile}
                disabled={launch.locked}
                onChoose={(root) => void profiles.change(() => setProfileInstallation(profile.id, root))} />}
              onPlay={() => {
                if (profile.gameId && isKhMelonMixGame(profile.gameId)) {
                  launch.playDs(profile.gameId, profile.id);
                  return;
                }
                if (product && profile.gameId) launch.play(product, profile.gameId, profile);
              }}
              onRename={(name) => void profiles.change(() => renameModProfile(profile.id, name))}
              onRemoveMod={(modId) => void profiles.change(() => unassignModFromProfile(profile.id, modId))}
              onDelete={(withSaves) => void profiles.change(() => deleteModProfile(profile.id, withSaves))}
              onOwnSaves={(own) => void profiles.change(() => setProfileOwnSaves(profile.id, own))}
              onActivate={() =>
                void profiles.change(async () => {
                  const state = await activateModProfile(profile.id);
                  if (profile.gameId) profiles.remember(profile.gameId, profile.id);
                  return state;
                })
              }
              onToggle={(modId, enabled) =>
                void profiles.change(() =>
                  setProfileModEnabled(profile.id, modId, enabled),
                )
              }
              onToggleOption={(modId, optionId, enabled) =>
                void profiles.change(() =>
                  setProfileModOptionEnabled(profile.id, modId, optionId, enabled),
                )
              }
              onToggleFolderMod={(folder, enabled) =>
                void profiles.change(() =>
                  setProfileFolderModEnabled(profile.id, folder, enabled),
                )
              }
              onMove={(moved, direction, folders) =>
                void profiles.change(() =>
                  moveProfileMod(profile.id, moved, direction, folders),
                )
              }
            />;
          })}
        </div>
      ) : (
        <div className="empty-state">
          <SlidersHorizontal size={34} aria-hidden="true" />
          <strong>{selectedGame === "all" ? t("Crea tu primer perfil") : t("No hay perfiles para este juego")}</strong>
          <p>{t("Pulsa Crear perfil y después añádele los mods que quieras usar.")}</p>
        </div>
      )}
    </section>
  );
}
