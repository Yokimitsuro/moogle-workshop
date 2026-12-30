import { Check } from "lucide-react";
import { t } from "../../i18n";
import { gameLabels, shortGameLabels } from "../../shared/gameLabels";
import { toggleGame } from "./sourceGames";

/** The two places of 358/2 Days have almost the same name. */
function placeName(game: string): string | undefined {
  if (game === "kh-358-2-days-port") return t("358/2 Days de PC");
  if (game === "kh-358-2-days") return t("358/2 Days de Nintendo DS");
}

/** Asks for the game of a mod, or for several when it works in all of them. */
export function GameChoice({ games, several, chosen, disabled, onChoose }: {
  games: string[];
  several: boolean;
  chosen: string[];
  disabled: boolean;
  onChoose: (games: string[]) => void;
}) {
  const names = games.filter((game) => chosen.includes(game)).map((game) => placeName(game) ?? gameLabels[game] ?? game);
  return <>
    <p>{several
      ? t("Este mod funciona en varios juegos. Marca dónde lo quieres. Puedes elegir más de uno.")
      : t("Este mod no dice de qué juego es. Elígelo.")}</p>
    <div className="game-filter" role="group" aria-label={t("Juego de destino")}>
      {games.map((game) => <button type="button" key={game} disabled={disabled} title={gameLabels[game]}
        aria-pressed={chosen.includes(game)} onClick={() => onChoose(toggleGame(chosen, game, several))}>
        {several && chosen.includes(game) && <Check size={14} aria-hidden="true" />}
        {placeName(game) ?? shortGameLabels[game] ?? game}
      </button>)}
    </div>
    {names.length > 0 && <p>{t("Elegido por ti:")} {names.join(", ")}</p>}
  </>;
}
