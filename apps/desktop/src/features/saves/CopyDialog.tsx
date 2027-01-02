import { Copy, FileDown, FileUp, FolderOpen, Save, TriangleAlert } from "lucide-react";
import { useState } from "react";
import { t } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import { useDialog } from "../../shared/useDialog";
import type { CopyTarget, SaveSlot } from "../../types";
import {
  canReceive, hasRoom, isForGame, isOfOtherVersion, placesIn, slotDetails, slotPlace, slotTitle, type SaveSource,
} from "./saveSources";
import type { SaveEditor } from "./useSaveEditor";

interface CopyDialogProps {
  slot: SaveSlot;
  from: SaveSource;
  saves: SaveEditor;
  /** The save comes from a file, and the player wants it in their game. */
  isImport?: boolean;
  onClose: () => void;
}

/** Nothing is lost in a free place, so it is the usual choice. */
const usualTarget = (to: SaveSource | null, slot: SaveSlot): CopyTarget | null =>
  to && hasRoom(to.file, slot) ? "new" : null;

/** Asks where a save goes: to a free place, or to the one of another save. */
export function CopyDialog({ slot, from, saves, isImport = false, onClose }: CopyDialogProps) {
  const dialog = useDialog();
  const { sources, busy, error } = saves;
  const isPossible = ({ file }: SaveSource) => canReceive(file, slot, from.file);
  const games = sources.filter(({ file }) => isForGame(file, slot));
  // An import only offers the ones that can have it. With only one there is nothing to ask.
  const destinations = isImport ? games.filter((game) => game.file.path !== from.file.path && isPossible(game)) : games;
  const only = isImport && destinations.length === 1 ? destinations[0]! : null;
  const [to, setTo] = useState<string | null>(only?.file.path ?? null);
  const [target, setTarget] = useState<CopyTarget | null>(usualTarget(only, slot));
  const destination = destinations.find(({ file }) => file.path === to) ?? null;
  const places = destination ? placesIn(destination.file, slot, from.file) : [];
  const replaced = target !== null && target !== "new" ? places.find(({ name }) => name === target.replace) : undefined;

  function choose(source: SaveSource) {
    setTo(source.file.path);
    setTarget(usualTarget(source, slot));
  }
  const open = (what: "file" | "folder") => () => void saves.open(what).then((files) => {
    const file = files.find((one) => isForGame(one, slot)) ?? files.at(0);
    if (!file) return;
    setTo(file.path);
    setTarget(null);
  });

  return <dialog ref={dialog} className="profile-launch-dialog save-copy" data-controller-dialog
    aria-labelledby="copy-save-title" onCancel={(event) => { event.preventDefault(); if (!busy) onClose(); }}>
    <h2 id="copy-save-title">{isImport ? t("Importar partida") : t("Copiar {name}", { name: slotTitle(slot) })}</h2>
    {isImport && <p className="save-imported"><strong>{slotPlace(slot)}</strong>{slotDetails(slot, true)}</p>}
    {only ? <p>{t("Irá a {title}.", { title: only.title })}</p> : <fieldset>
      {destinations.length > 0 && <legend>{t("¿A dónde?")}</legend>}
      {destinations.map((source) => <Destination key={source.file.path} source={source} busy={busy}
        isPossible={isPossible(source)} isChosen={source.file.path === to}
        onChoose={() => choose(source)} />)}
      {isImport && destinations.length === 0 && <p>{sources.some(({ file }) => file.path !== from.file.path && isOfOtherVersion(file, slot))
        ? t("Esta partida es de otra versión del juego y no sirve en la de este PC.")
        : t("No hemos encontrado partidas de este juego en este PC. Guarda una vez en él y vuelve a intentarlo.")}</p>}
      {(!isImport || destinations.length === 0) && <div className="save-open">
        <p>{t("¿A una consola? Abre la partida que ya tengas en ella:")}</p>
        <button type="button" className="secondary-button" disabled={busy} onClick={open("file")}>
          <FileUp size={15} />{t("Abrir archivo")}
        </button>
        <button type="button" className="secondary-button" disabled={busy} onClick={open("folder")}>
          <FolderOpen size={15} />{t("Abrir carpeta")}
        </button>
      </div>}
      {to && !destination && <p className="source-error" role="alert">
        {sources.some(({ file }) => file.path === to && isOfOtherVersion(file, slot))
          ? t("Ese archivo es de otra versión del juego, y sus partidas no son compatibles.")
          : t("En ese archivo no hay ninguna partida de este juego que se pueda sustituir.")}
      </p>}
    </fieldset>}
    {destination && <fieldset className="save-places">
      <legend>{t("¿En qué hueco?")}</legend>
      {hasRoom(destination.file, slot) && <label>
        <input type="radio" name="place" disabled={busy} checked={target === "new"} onChange={() => setTarget("new")} />
        <span>{t("En uno nuevo")}<small>{t("No se pierde ninguna partida.")}</small></span>
      </label>}
      {places.map((other) => <label key={other.name}>
        <input type="radio" name="place" disabled={busy} onChange={() => setTarget({ replace: other.name })}
          checked={other === replaced} />
        <span>{t("En lugar de: {name}", { name: slotTitle(other) })}<small>{slotDetails(other, false)}</small></span>
      </label>)}
    </fieldset>}
    {replaced && <p className="save-warning" role="alert"><TriangleAlert size={18} aria-hidden="true" /><span>
      <strong>{t("Se va a sobrescribir {name}.", { name: slotTitle(replaced) })}</strong>{" "}
      {t("Guardamos antes una copia: si te arrepientes, pulsa Deshacer.")}
    </span></p>}
    {error && <p className="source-error" role="alert">{explainError(error)}</p>}
    <div className="profile-launch-actions">
      {!isImport && <button type="button" className="secondary-button" disabled={busy}
        onClick={() => void saves.exportSlot(from.file.path, slot).then((done) => { if (done) onClose(); })}>
        <Save size={15} />{t("Guardar en un archivo")}
      </button>}
      <button type="button" className="secondary-button" data-close-question disabled={busy} onClick={onClose}>{t("Cancelar")}</button>
      <button type="button" className="primary-button" disabled={busy || !destination || !target} onClick={() => {
        if (!destination || !target) return;
        void saves.copy(from.file.path, slot, destination.file.path, target).then((done) => { if (done) onClose(); });
      }}>
        {isImport ? <FileDown size={15} /> : <Copy size={15} />}
        {replaced ? t("Sobrescribir") : isImport ? t("Importar") : t("Copiar")}
      </button>
    </div>
  </dialog>;
}

function Destination({ source, busy, isPossible, isChosen, onChoose }: {
  source: SaveSource; busy: boolean; isPossible: boolean; isChosen: boolean; onChoose: () => void;
}) {
  return <label title={source.file.path}>
    <input type="radio" name="destination" disabled={busy || !isPossible} checked={isChosen} onChange={onChoose} />
    <span>
      {source.title}
      {!isPossible && <small>{source.file.readOnly
        ? t("De aquí solo se pueden sacar partidas.")
        : t("Guarda antes una vez en ese juego.")}</small>}
    </span>
  </label>;
}
