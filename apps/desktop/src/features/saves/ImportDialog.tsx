import { useState } from "react";
import { t } from "../../i18n";
import { useDialog } from "../../shared/useDialog";
import type { SaveSlot } from "../../types";
import { CopyDialog } from "./CopyDialog";
import { slotDetails, slotProblem, slotTitle, type SaveSource } from "./saveSources";
import type { SaveEditor } from "./useSaveEditor";

interface Picked { from: SaveSource; slot: SaveSlot }

/** Puts a save of a file in the game of the player. It asks which one only when there are several. */
export function ImportDialog({ paths, saves, onClose }: {
  paths: readonly string[]; saves: SaveEditor; onClose: () => void;
}) {
  const [chosen, setChosen] = useState<Picked | null>(null);
  const files = saves.sources.filter(({ file }) => paths.includes(file.path));
  const all = files.flatMap((from) => from.file.slots.map((slot) => ({ from, slot })));
  const [first] = all;
  const picked = chosen ?? (all.length === 1 && first && !first.slot.problem ? first : null);
  return picked
    ? <CopyDialog slot={picked.slot} from={picked.from} saves={saves} isImport onClose={onClose} />
    : <PickSave all={all} onPick={setChosen} onClose={onClose} />;
}

function PickSave({ all, onPick, onClose }: {
  all: readonly Picked[]; onPick: (picked: Picked) => void; onClose: () => void;
}) {
  const dialog = useDialog();
  return <dialog ref={dialog} className="profile-launch-dialog save-pick" data-controller-dialog
    aria-labelledby="pick-save-title" onCancel={(event) => { event.preventDefault(); onClose(); }}>
    <h2 id="pick-save-title">{t("¿Qué partida quieres importar?")}</h2>
    <ul className="save-slots">
      {all.map((one) => {
        const title = slotTitle(one.slot);
        const problem = slotProblem(one.slot);
        return <li key={`${one.from.file.path}\n${one.slot.name}`}>
          <div>
            <strong>{title}</strong>
            <small>{problem ?? slotDetails(one.slot, true)}</small>
          </div>
          {!problem && <button type="button" className="secondary-button"
            aria-label={t("Importar {name}", { name: title })} onClick={() => onPick(one)}>{t("Elegir")}</button>}
        </li>;
      })}
    </ul>
    <div className="profile-launch-actions">
      <button type="button" className="secondary-button" data-close-question onClick={onClose}>{t("Cancelar")}</button>
    </div>
  </dialog>;
}
