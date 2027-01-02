import { ExternalLink, FolderOpen } from "lucide-react";
import { gameLabels, shortGameLabels } from "../../shared/gameLabels";
import { t } from "../../i18n";
import { GameMark } from "../library/GameCover";
import { gameStyle } from "../themes/themes";
import { SearchBox } from "./RepositorySearch";

/** The games with a page in Nexus Mods, in the order of the series. */
export const nexusGames = [
  "kh1-final-mix",
  "kh-re-chain-of-memories",
  "kh2-final-mix",
  "kh-birth-by-sleep-final-mix",
  "kh-dream-drop-distance-hd",
  "kh-0.2-birth-by-sleep",
  "kh3-remind",
  "kh-358-2-days",
  "kh-recoded",
  "kh-melody-of-memory",
];

/** Opens the pages of Nexus Mods. Their files are downloaded there and added here. */
export function NexusCatalog({ query, onQuery, onOpen, onAddFile }: {
  query: string;
  onQuery: (query: string) => void;
  onOpen: (game: string) => void;
  onAddFile: () => void;
}) {
  const text = query.trim();
  return <>
    <div className="nexus-steps">
      <p>{t("Elige un juego para ver sus mods en Nexus Mods. Cuando descargues uno, añade aquí su archivo.")}</p>
      <button type="button" className="secondary-button" onClick={onAddFile}>
        <FolderOpen size={16} />{t("Añadir un archivo")}
      </button>
    </div>
    <div className="source-input-row nexus-search">
      <SearchBox label={t("Buscar en Nexus Mods")} placeholder={t("Escribe qué buscas y elige el juego…")}
        value={query} onChange={onQuery} />
    </div>
    <div className="nexus-games">
      {nexusGames.map((game) => <button type="button" key={game} className="library-game nexus-game"
        style={gameStyle(game)} onClick={() => onOpen(game)}>
        <GameMark gameId={game} label={shortGameLabels[game]} />
        <span className="nexus-game-copy">
          <strong>{gameLabels[game]}</strong>
          <small>{text ? t("Buscar «{text}»", { text }) : t("Ver sus mods")}<ExternalLink size={14} aria-hidden="true" /></small>
        </span>
      </button>)}
    </div>
  </>;
}
