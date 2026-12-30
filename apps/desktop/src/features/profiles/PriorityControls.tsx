import { ArrowDown, ArrowUp, ChevronsDown, ChevronsUp } from "lucide-react";
import { t } from "../../i18n";
import type { ModMoveDirection } from "./modOrder";

const moves = [
  { direction: "earlier", label: "Subir {name} una posición", icon: ArrowUp, size: 14, atEnd: false },
  { direction: "first", label: "Llevar {name} al principio", icon: ChevronsUp, size: 16, atEnd: false },
  { direction: "later", label: "Bajar {name} una posición", icon: ArrowDown, size: 14, atEnd: true },
  { direction: "last", label: "Llevar {name} al final", icon: ChevronsDown, size: 16, atEnd: true },
] as const;

/** The arrows that move a mod in the list of a profile. */
export function PriorityControls({ name, first, last, locked, onMove }: {
  name: string;
  first: boolean;
  last: boolean;
  locked: boolean;
  onMove: (button: HTMLButtonElement, direction: ModMoveDirection) => void;
}) {
  return (
    <div className="priority-controls" role="group" aria-label={t("Orden de prioridad de {name}", { name })}>
      {moves.map(({ direction, label, icon: Icon, size, atEnd }) => (
        <button
          type="button"
          key={direction}
          disabled={locked || (atEnd ? last : first)}
          onClick={(event) => onMove(event.currentTarget, direction)}
          aria-label={t(label, { name })}
          title={t(label, { name })}
        >
          <Icon size={size} />
        </button>
      ))}
    </div>
  );
}
