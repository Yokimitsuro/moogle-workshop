import { ImagePlus, Undo2 } from "lucide-react";
import type { CSSProperties, ReactNode } from "react";
import { t } from "../../i18n";
import { usePicturePicker } from "../../shared/usePicturePicker";
import { readGamePicture } from "../themes/picture";
import { setGamePicture, useGamePicture } from "./gamePictures";

/** The picture of a game, with its short name on top. */
export function GameMark({ gameId, label, children }: { gameId: string; label: string | undefined; children?: ReactNode }) {
  const picture = useGamePicture(gameId);
  return <span className={"library-game-mark" + (picture ? " own" : "")}
    style={picture ? { "--game-art": `url("${picture}")` } as CSSProperties : undefined}>
    <span>{label}</span>
    {children}
  </span>;
}

/** The same one, and what to do to have another picture. */
export function GameCover({ gameId, name, label }: { gameId: string; name: string; label: string }) {
  const isOwn = useGamePicture(gameId) !== null;
  const { error, choose, picker } = usePicturePicker(async (file) => setGamePicture(gameId, await readGamePicture(file)));
  const restore = (button: HTMLButtonElement) => {
    // This button goes away, so the keyboard and the controller go to the next one.
    (button.nextElementSibling as HTMLElement | null)?.focus();
    setGamePicture(gameId, null);
  };
  return <>
    <GameMark gameId={gameId} label={label}>
      {isOwn && <button type="button" className="icon-button" title={t("Volver a la imagen original")}
        aria-label={t("Volver a la imagen original de {name}", { name })} onClick={(event) => restore(event.currentTarget)}>
        <Undo2 size={16} />
      </button>}
      <button type="button" className="icon-button" title={t("Cambiar imagen")}
        aria-label={t("Cambiar la imagen de {name}", { name })} onClick={choose}>
        <ImagePlus size={16} />
      </button>
    </GameMark>
    {picker}
    {error && <p className="source-error" role="alert">{error}</p>}
  </>;
}
