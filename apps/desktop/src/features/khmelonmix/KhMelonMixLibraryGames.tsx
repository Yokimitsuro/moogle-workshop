import { Play, RefreshCw, Settings2, TriangleAlert } from "lucide-react";
import { t } from "../../i18n";
import type { KhMelonMixStatus, ProfileSummary } from "../../types";
import { GameProfilePicker } from "../profiles/GameProfilePicker";
import { gameStyle } from "../themes/themes";
import { KH_DAYS_GAME_ID, KH_RECODED_GAME_ID } from "./khMelonMixGames";

export function KhMelonMixLibraryGames({ status, profiles, selectedGame, selectedProfile,
  launchingGame, onSelectProfile, onPlay, onConfigure }: {
  status: KhMelonMixStatus | null;
  profiles: ProfileSummary[];
  selectedGame: string | null;
  selectedProfile: (gameId: string) => ProfileSummary | null;
  launchingGame: string | null;
  onSelectProfile: (gameId: string, profileId: string | null) => void;
  onPlay: (gameId: string, profileId: string | null) => void;
  onConfigure: () => void;
}) {
  if (!status?.installed) return null;
  const games = [
    { id: KH_DAYS_GAME_ID, short: "Days", name: "KINGDOM HEARTS 358/2 Days", available: status.daysAvailable, file: "days.nds" },
    { id: KH_RECODED_GAME_ID, short: "Re:coded", name: "KINGDOM HEARTS Re:coded", available: status.recodedAvailable, file: "recoded.nds" },
  ].filter((game) => game.available && (!selectedGame || selectedGame === game.id));
  if (!games.length) return null;
  return (
    <section className="ds-library" aria-labelledby="ds-library-title">
      <div className="section-heading">
        <div><small>{t("Nintendo DS mediante KHMelonMix")}</small><h2 id="ds-library-title">{t("Tus ROMs")}</h2></div>
        <button type="button" className="secondary-button" onClick={onConfigure}><Settings2 size={16} />{t("Configurar")}</button>
      </div>
      {!status.romDirectory && (
        <p className="tool-warning" role="alert"><TriangleAlert size={18} />
          <span><strong>{t("Aún no has seleccionado una carpeta de ROMs.")}</strong><small>{t("Configúrala para mostrar y jugar tus títulos de Nintendo DS.")}</small></span>
        </p>
      )}
      <div className="library-games">
        {games.map((game) => (
          <article className="library-game" style={gameStyle(game.id)} key={game.id}
            data-search-target={`game:${game.id}:khmelonmix`}>
            <div className="library-game-mark"><span>{game.short}</span></div>
            <div className="library-game-copy">
              <strong>{game.name}</strong>
              <small>{game.available ? t("ROM detectada") : t("No encontrada: {file}", { file: game.file })}</small>
            </div>
            <GameProfilePicker gameName={game.name}
              profiles={profiles.filter((profile) => profile.gameId === game.id && profile.productId === "khmelonmix")}
              selected={selectedProfile(game.id)} disabled={launchingGame !== null}
              onSelect={(id) => onSelectProfile(game.id, id)} />
            <div className="library-game-actions ds-game-actions">
              <button type="button" className="secondary-button" disabled
                title={t("La compatibilidad con mods para estos juegos llegará más adelante.")}>
                <Settings2 size={16} />{t("Mods próximamente")}
              </button>
              <button type="button" className="play-button" disabled={launchingGame !== null}
                onClick={() => onPlay(game.id, selectedProfile(game.id)?.id ?? null)}>
                {launchingGame === game.id ? <RefreshCw className="spinning" size={16} /> : <Play size={16} fill="currentColor" />}
                {t("Jugar")}
              </button>
            </div>
          </article>
        ))}
      </div>
    </section>
  );
}
