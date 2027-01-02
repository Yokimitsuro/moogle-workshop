import { Copy, FileUp, FolderOpen, Save } from "lucide-react";
import { useState } from "react";
import { t } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import { useDialog } from "../../shared/useDialog";
import type { CopyTarget, SaveSlot } from "../../types";
import { isForGame, isOfOtherVersion, slotDetails, slotsToReplace, slotTitle, type SaveSource } from "./saveSources";
import type { SaveEditor } from "./useSaveEditor";

/** Asks where a save goes: to a free place, or to the one of another save. */
export function CopyDialog({ slot, from, saves, onClose }: {
  slot: SaveSlot; from: SaveSource; saves: SaveEditor; onClose: () => void;
}) {
  const dialog = useDialog();
  const [to, setTo] = useState<string | null>(null);
  const [target, setTarget] = useState<CopyTarget | null>(null);
  const { sources, busy, error } = saves;

  const destinations = sources.filter(({ file }) => isForGame(file, slot));
  const places = ({ file }: SaveSource) => {
    const isSame = file.path === from.file.path;
    return slotsToReplace(file, slot).filter((other) => !isSame || other.name !== slot.name);
  };
  const isFree = ({ file }: SaveSource) => file.newSlot === slot.kind;
  const canReceive = (source: SaveSource) => !source.file.readOnly && (isFree(source) || places(source).length > 0);
  const destination = destinations.find(({ file }) => file.path === to) ?? null;
  const opened = sources.find(({ file }) => file.path === to);

  function choose(source: SaveSource) {
    setTo(source.file.path);
    // Nothing is lost there, so it is the usual choice.
    setTarget(isFree(source) ? "new" : null);
  }
  const open = (what: "file" | "folder") => () => void saves.open(what).then((files) => {
    const file = files.find((one) => isForGame(one, slot)) ?? files.at(0);
    if (!file) return;
    setTo(file.path);
    setTarget(null);
  });

  return <dialog ref={dialog} className="profile-launch-dialog save-copy" data-controller-dialog
    aria-labelledby="copy-save-title" onCancel={(event) => { event.preventDefault(); onClose(); }}>
    <h2 id="copy-save-title">{t("Copiar {name}", { name: slotTitle(slot) })}</h2>
    <fieldset>
      <legend>{t("¿A dónde?")}</legend>
      {destinations.map((source) => {
        const isPossible = canReceive(source);
        return <label key={source.file.path} title={source.file.path}>
          <input type="radio" name="destination" disabled={busy || !isPossible}
            checked={source.file.path === to} onChange={() => choose(source)} />
          <span>
            {source.title}
            {!isPossible && <small>{source.file.readOnly
              ? t("De aquí solo se pueden sacar partidas.")
              : t("Guarda antes una vez en ese juego.")}</small>}
          </span>
        </label>;
      })}
      <div className="save-open">
        <p>{t("¿A una consola? Abre la partida que ya tengas en ella:")}</p>
        <button type="button" className="secondary-button" disabled={busy} onClick={open("file")}>
          <FileUp size={15} />{t("Abrir archivo")}
        </button>
        <button type="button" className="secondary-button" disabled={busy} onClick={open("folder")}>
          <FolderOpen size={15} />{t("Abrir carpeta")}
        </button>
      </div>
      {to && !destination && <p className="source-error" role="alert">
        {opened && isOfOtherVersion(opened.file, slot)
          ? t("Ese archivo es de otra versión del juego, y sus partidas no son compatibles.")
          : t("En ese archivo no hay ninguna partida de este juego que se pueda sustituir.")}
      </p>}
    </fieldset>
    {destination && <fieldset className="save-places">
      <legend>{t("¿En qué hueco?")}</legend>
      {isFree(destination) && <label>
        <input type="radio" name="place" disabled={busy} checked={target === "new"} onChange={() => setTarget("new")} />
        <span>{t("En uno nuevo")}<small>{t("No se pierde ninguna partida.")}</small></span>
      </label>}
      {places(destination).map((other) => <label key={other.name}>
        <input type="radio" name="place" disabled={busy} onChange={() => setTarget({ replace: other.name })}
          checked={target !== null && target !== "new" && target.replace === other.name} />
        <span>{t("En lugar de: {name}", { name: slotTitle(other) })}<small>{slotDetails(other, false)}</small></span>
      </label>)}
    </fieldset>}
    {error && <p className="source-error" role="alert">{explainError(error)}</p>}
    <div className="profile-launch-actions">
      <button type="button" className="secondary-button" disabled={busy}
        onClick={() => void saves.exportSlot(from.file.path, slot).then((done) => { if (done) onClose(); })}>
        <Save size={15} />{t("Guardar en un archivo")}
      </button>
      <button type="button" className="secondary-button" data-close-question onClick={onClose}>{t("Cancelar")}</button>
      <button type="button" className="primary-button" disabled={busy || !destination || !target} onClick={() => {
        if (!destination || !target) return;
        void saves.copy(from.file.path, slot, destination.file.path, target).then((done) => { if (done) onClose(); });
      }}><Copy size={15} />{t("Copiar")}</button>
    </div>
  </dialog>;
}
