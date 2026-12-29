import { Settings2 } from "lucide-react";
import { t } from "../../i18n";
import { shortGameLabels } from "../../shared/gameLabels";
import { shortProductName } from "../installations/products";
import { KhMelonMixLibraryGames } from "../khmelonmix/KhMelonMixLibraryGames";
import { isKhMelonMixGame, khMelonMixProduct } from "../khmelonmix/khMelonMixGames";
import type { KhMelonMix } from "../khmelonmix/useKhMelonMix";
import type { GameLaunch } from "../play/useGameLaunch";
import { profilesForGame } from "../profiles/gameProfiles";
import type { ModProfiles } from "../profiles/useModProfiles";
import type { ProductSlot } from "../../types";
import { libraryGames, type LibraryCollection } from "./libraryGames";
import { LibraryGameCard } from "./LibraryGameCard";

export function LibraryView({
  products, loading, collection, onCollection, profiles, launch, melonMix, onShowMods, onConfigure,
}: {
  products: ProductSlot[];
  loading: boolean;
  collection: LibraryCollection;
  onCollection: (collection: LibraryCollection) => void;
  profiles: ModProfiles;
  launch: GameLaunch;
  melonMix: KhMelonMix;
  onShowMods: (gameId: string) => void;
  onConfigure: () => void;
}) {
  return (
    <>
      <section className="library-section" aria-label={t("Juegos individuales")}>
        <div className="section-heading library-heading">
          <div>
            <h1>{t("Biblioteca")}</h1>
            <p>{t("Elige un juego y un perfil, y pulsa Jugar.")}</p>
          </div>
          <button
            type="button"
            className="secondary-button"
            onClick={onConfigure}
          >
            <Settings2 size={16} />
            {t("Instalaciones")}
          </button>
        </div>
        <div className="game-filter collection-filter" role="group" aria-label={t("Filtrar por colección")}>
          <button type="button" aria-pressed={collection === "all"} onClick={() => onCollection("all")}>
            {t("Todas las colecciones")}
          </button>
          {products.map((product) => (
            <button key={product.id} type="button" aria-pressed={collection === product.id}
              onClick={() => onCollection(product.id)}>
              {shortProductName(product.id)}
            </button>
          ))}
          {melonMix.games.map((gameId) => (
            <button key={gameId} type="button" aria-pressed={collection === gameId}
              onClick={() => onCollection(gameId as LibraryCollection)}>
              {shortGameLabels[gameId] ?? gameId}
            </button>
          ))}
        </div>
        <div className="library-games" aria-busy={loading}>
          {libraryGames(products, collection).map(({ product, gameId }) => {
            const selected = profiles.forGame(product, gameId);
            return (
              <LibraryGameCard
                key={gameId}
                product={product}
                gameId={gameId}
                profiles={profilesForGame(profiles.all, product, gameId)}
                selected={selected}
                locked={launch.locked}
                launching={launch.launchingGame === gameId}
                onSelectProfile={(id) => profiles.remember(gameId, id)}
                onShowMods={() => onShowMods(gameId)}
                onPlay={() => launch.play(product, gameId, selected)}
                onConfigure={onConfigure}
              />
            );
          })}
        </div>
      </section>

      {(collection === "all" || isKhMelonMixGame(collection)) && (
        <KhMelonMixLibraryGames
          status={melonMix.status}
          profiles={profiles.all}
          selectedGame={isKhMelonMixGame(collection) ? collection : null}
          selectedProfile={(gameId) => profiles.forGame(khMelonMixProduct, gameId)}
          launchingGame={launch.pending ? "profile-preparation" : launch.launchingGame}
          onSelectProfile={profiles.remember}
          onShowMods={onShowMods}
          onPlay={launch.playDs}
          onConfigure={onConfigure}
        />
      )}
    </>
  );
}
