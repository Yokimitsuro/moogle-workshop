import { Copy, Pencil } from "lucide-react";
import { t } from "../../i18n";
import type { SaveSlot } from "../../types";
import { slotDetails, slotTitle, type SaveSource } from "./saveSources";

function problemText(problem: SaveSlot["problem"]): string | null {
  if (problem === "damaged") return t("Esta partida está dañada.");
  if (problem === "other-version") return t("Es de una versión del juego que no se puede usar aquí.");
  return null;
}

/** The saves of a file. */
export function SlotList({ source, busy, onEdit, onCopy }: {
  source: SaveSource;
  busy: boolean;
  onEdit: (slot: SaveSlot) => void;
  onCopy: (slot: SaveSlot) => void;
}) {
  const { file, found } = source;
  if (file.slots.length === 0) return <div className="empty-state">
    <strong>{t("Este juego todavía no tiene partidas")}</strong>
    {!file.newSlot && <p>{t("Para traer una de otro sitio, guarda antes una vez en el juego.")}</p>}
  </div>;
  return <>
    {file.readOnly && <p className="source-hint">
      {t("De este tipo de archivo solo se pueden sacar partidas. Cópialas a otro sitio para cambiarlas.")}
    </p>}
    <ul className="save-slots">
      {file.slots.map((slot) => {
        const title = slotTitle(slot);
        const problem = problemText(slot.problem);
        return <li key={slot.name}>
          <div>
            <strong>{title}</strong>
            <small>{problem ?? slotDetails(slot, !found)}</small>
          </div>
          {!problem && <>
            {!file.readOnly && <button type="button" className="secondary-button" disabled={busy}
              aria-label={t("Editar {name}", { name: title })} onClick={() => onEdit(slot)}>
              <Pencil size={15} />{t("Editar")}
            </button>}
            <button type="button" className="secondary-button" disabled={busy}
              aria-label={t("Copiar {name}", { name: title })} onClick={() => onCopy(slot)}>
              <Copy size={15} />{t("Copiar")}
            </button>
          </>}
        </li>;
      })}
    </ul>
  </>;
}
