import { Boxes, Play, RefreshCw, Settings2 } from "lucide-react";
import { t } from "../../i18n";
import { gameLabels, shortGameLabels } from "../../shared/gameLabels";
import { canInstallMods, profileInstallation } from "../installations/products";
import { GameProfilePicker } from "../profiles/GameProfilePicker";
import { searchTargetKey } from "../search/localSearch";
import { gameStyle } from "../themes/themes";
import type { ProductSlot, ProfileSummary } from "../../types";

export function LibraryGameCard({
  product, gameId, profiles, selected, locked, launching, onSelectProfile, onShowMods, onPlay, onConfigure,
}: {
  product: ProductSlot;
  gameId: string;
  profiles: ProfileSummary[];
  selected: ProfileSummary | null;
  locked: boolean;
  launching: boolean;
  onSelectProfile: (profileId: string | null) => void;
  onShowMods: () => void;
  onPlay: () => void;
  onConfigure: () => void;
}) {
  const installation = profileInstallation(product, selected);
  return (
    <article className="library-game" style={gameStyle(gameId)}
      data-search-target={searchTargetKey({ kind: "game", gameId, productId: product.id })}>
      <div className="library-game-mark">
        <span>{shortGameLabels[gameId] ?? gameId}</span>
      </div>
      <div className="library-game-copy">
        <strong>{gameLabels[gameId] ?? gameId}</strong>
        <small className={installation ? undefined : "missing"}>
          {installation
            ? t("Listo para jugar") + " · " + installation.store
            : selected?.installation
              ? t("La instalación de este perfil ya no está")
              : t("Falta indicar dónde está instalado")}
        </small>
      </div>
      {canInstallMods(gameId) && <GameProfilePicker gameName={gameLabels[gameId] ?? gameId}
        profiles={profiles} selected={selected} disabled={locked}
        onSelect={onSelectProfile} />}
      <div className="library-game-actions">
        <button
          type="button"
          className="secondary-button"
          onClick={onShowMods}
        >
          <Boxes size={16} />
          Mods
        </button>
        <button
          type="button"
          className="play-button"
          onClick={installation ? onPlay : onConfigure}
          disabled={locked}
        >
          {launching ? (
            <RefreshCw className="spinning" size={16} />
          ) : installation ? (
            <Play size={16} fill="currentColor" />
          ) : (
            <Settings2 size={16} />
          )}
          {installation ? t("Jugar") : t("Configurar")}
        </button>
      </div>
    </article>
  );
}
