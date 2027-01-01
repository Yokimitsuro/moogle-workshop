import { CircleCheck, FolderOpen, FolderSearch, PackageOpen, Undo2 } from "lucide-react";
import { currentLocale, t } from "../../i18n";
import type { ExtractedGame } from "../../types";
import { GameKey } from "./GameKey";
import { hasFiles } from "./modDraft";
import { canUseRelease } from "./releaseDraft";
import { ChosenRelease, ReleaseAddress } from "./ReleaseSource";
import type { Extraction, ModCreator } from "./useModCreator";

/** How the folder of the player must be. It depends on the game. */
function folderHelp(game: string): string {
  if (game === "kh3-remind" || game === "kh-0.2-birth-by-sleep") {
    return t("Elige la carpeta con tus archivos: los .pak que ya tengas, o archivos sueltos en las mismas carpetas que en el juego.");
  }
  if (game === "kh-358-2-days-port") {
    return t("Elige la carpeta del mod, la misma que pondrías en la carpeta mods del juego.");
  }
  if (game === "kh-coded") {
    return t("Elige la carpeta que tiene dentro data, fonts, hd, lang o sd con los archivos que cambias.");
  }
  if (game === "kh-melody-of-memory") {
    return t("Elige la carpeta que tiene dentro AssetBundles, Data, Japan, Sead o World con los archivos que cambias.");
  }
  return t("Elige la carpeta del mod. Dentro, cada archivo debe estar en la misma carpeta que en el juego, por ejemplo obj o remastered.");
}

const amount = (value: number) => new Intl.NumberFormat(currentLocale()).format(value);

function gigabytes(bytes: number): string {
  return new Intl.NumberFormat(currentLocale(), { maximumSignificantDigits: 2 }).format(bytes / 1e9);
}

/** The files can come from the game itself, from a folder of the player or from a release. */
export function FilesStep({ creator }: { creator: ModCreator }) {
  const { draft, extraction, working } = creator;
  if (draft.release) return <ChosenRelease creator={creator} release={draft.release} />;
  if (draft.folder) return <ChosenFolder creator={creator} folder={draft.folder} />;
  const hasRelease = canUseRelease(draft.game);
  const ownFolder = <>
    <p>{folderHelp(draft.game)}</p>
    <button className="secondary-button" type="button" disabled={working} onClick={creator.chooseFolder}>
      <FolderOpen size={16} />
      {t("Elegir carpeta")}
    </button>
  </>;
  if (!extraction && !hasRelease) return <div className="creator-choice">{ownFolder}</div>;
  return (
    <div className="creator-choices">
      {extraction && <ExtractGame extraction={extraction} working={working} />}
      <div className="creator-choice">
        <h3>{t("Ya tengo mis archivos")}</h3>
        {ownFolder}
      </div>
      {hasRelease && <ReleaseAddress creator={creator} />}
    </div>
  );
}

function ExtractGame({ extraction, working }: { extraction: Extraction; working: boolean }) {
  const { info, installed, withRemastered } = extraction;
  const needsKey = info.key !== null && !extraction.key.trim();
  return (
    <div className="creator-choice main">
      <h3>{t("Empezar desde el juego")}</h3>
      <p>{t("Copia los archivos del juego en una carpeta para que puedas cambiarlos. El juego no se toca.")}</p>
      {installed ? <>
        <GameKey extraction={extraction} working={working} />
        {info.remastered !== null && <label className="creator-check">
          <input type="checkbox" checked={withRemastered} disabled={working}
            onChange={(event) => extraction.setWithRemastered(event.target.checked)} />
          {t("Incluir las imágenes y los sonidos en HD")}
        </label>}
        <p>{info.original === null ? t("Ocupa muchos GB y puede tardar varios minutos.")
          : t("Ocupa unos {size} GB y puede tardar varios minutos.", {
            size: gigabytes(info.original + (withRemastered ? info.remastered ?? 0 : 0)),
          })}</p>
      </> : <p>{t("Para extraerlo, el juego tiene que estar instalado y aparecer en tu Biblioteca.")}</p>}
      <button className="primary-button" type="button" disabled={working || !installed || needsKey}
        onClick={extraction.extract}>
        <PackageOpen size={16} />
        {t("Extraer juego")}
      </button>
    </div>
  );
}

function ChosenFolder({ creator, folder }: { creator: ModCreator; folder: string }) {
  const { draft, extraction, extracted, working } = creator;
  return <>
    {extracted && <Extracted game={extracted} />}
    <code className="creator-folder" title={folder}>{folder}</code>
    {extraction && !draft.review && <ol className="creator-steps">
      <li>{t("Abre la carpeta y cambia los archivos que quieras con tus programas. Deja los demás como están.")}</li>
      <li>{t("Vuelve aquí y pulsa «Buscar mis cambios». El mod solo llevará lo que hayas cambiado.")}</li>
    </ol>}
    {/* The changed files of this game are encrypted again to go in the mod. */}
    {extraction?.info.key === "password" && <GameKey extraction={extraction} working={working} />}
    <div className="creator-actions">
      <button className={hasFiles(draft.review) ? "secondary-button" : "primary-button"} type="button"
        disabled={working} onClick={creator.findChanges}>
        <FolderSearch size={16} />
        {extraction ? t("Buscar mis cambios") : t("Leer la carpeta")}
      </button>
      <button className="secondary-button" type="button" disabled={working} onClick={() => creator.openFolder(folder)}>
        <FolderOpen size={16} />
        {t("Abrir carpeta")}
      </button>
      <button className="secondary-button" type="button" disabled={working} onClick={creator.leaveFolder}>
        <Undo2 size={16} />
        {t("Usar otra carpeta")}
      </button>
    </div>
  </>;
}

function Extracted({ game }: { game: ExtractedGame }) {
  return (
    <div className="folder-note good" role="status">
      <CircleCheck size={18} aria-hidden="true" />
      <div>
        <p>{t("Juego extraído: {count} archivos.", { count: amount(game.files) })}</p>
        {game.missing > 0 && <small>
          {t("Hay {count} archivos del juego que todavía no sabemos extraer.", { count: amount(game.missing) })}
        </small>}
      </div>
    </div>
  );
}
