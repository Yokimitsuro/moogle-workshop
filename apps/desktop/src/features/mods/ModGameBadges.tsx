import { t } from "../../i18n";
import { gameLabels } from "../../shared/gameLabels";
import { gameStyle } from "../themes/themes";

export function ModGameBadges({ games }: { games: string[] }) {
  return <div className="mod-game-badges" aria-label={t("Juego del mod")}>
    {games.map((game) => <span key={game} style={gameStyle(game)}>{gameLabels[game] ?? game}</span>)}
  </div>;
}
