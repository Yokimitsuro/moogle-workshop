import { t } from "../../i18n";
import { gameLabels } from "../../shared/gameLabels";
import type { ModSummary } from "../../types";
import { gameStyle } from "../themes/themes";

export function ModGameBadges({ mod }: { mod: ModSummary }) {
  const games = [...new Set(mod.variants.flatMap((variant) => variant.games))];
  return <div className="mod-game-badges" aria-label={t("Juego del mod")}>
    {games.map((game) => <span key={game} style={gameStyle(game)}>{gameLabels[game] ?? game}</span>)}
  </div>;
}
