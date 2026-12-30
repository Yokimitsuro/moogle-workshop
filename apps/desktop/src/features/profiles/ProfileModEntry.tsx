import { ArrowDown, ArrowUp, ChevronsDown, ChevronsUp, Trash2, TriangleAlert } from "lucide-react";
import { t } from "../../i18n";
import { ModArtwork } from "../mods/ModArtwork";
import type { ClashNote } from "./modClashes";
import type { ModMoveDirection } from "./modOrder";
import { ModSwitch } from "./ModSwitch";
import type { ModSummary, ProfileModSummary } from "../../types";

const moves = [
  { direction: "earlier", label: "Subir {name} una posición", icon: ArrowUp, size: 14, atEnd: false },
  { direction: "first", label: "Llevar {name} al principio", icon: ChevronsUp, size: 16, atEnd: false },
  { direction: "later", label: "Bajar {name} una posición", icon: ArrowDown, size: 14, atEnd: true },
  { direction: "last", label: "Llevar {name} al final", icon: ChevronsDown, size: 16, atEnd: true },
] as const;

/** Mods read from Git carry a generated version that means nothing to people. */
function isGitVersion(version: string): boolean {
  return version.startsWith("0.0.0+git.");
}

export function ProfileModEntry({
  mod, pack, clashes, first, last, busy, locked, onMove, onToggle, onToggleOption, onRemove,
}: {
  mod: ProfileModSummary;
  /** The imported package, for its picture. */
  pack: ModSummary | undefined;
  clashes: ClashNote[];
  first: boolean;
  last: boolean;
  busy: boolean;
  /** Saving, or a profile that can no longer be edited. */
  locked: boolean;
  onMove: (button: HTMLButtonElement, direction: ModMoveDirection) => void;
  onToggle: () => void;
  onToggleOption: (optionId: string, enabled: boolean) => void;
  onRemove: () => void;
}) {
  return (
    <div className={"profile-mod-entry " + (mod.enabled ? "" : "off")}>
    <div className="profile-mod-row">
      <div className="priority-controls" role="group" aria-label={t("Orden de prioridad de {name}", { name: mod.name })}>
        {moves.map(({ direction, label, icon: Icon, size, atEnd }) => (
          <button
            type="button"
            key={direction}
            disabled={locked || (atEnd ? last : first)}
            onClick={(event) => onMove(event.currentTarget, direction)}
            aria-label={t(label, { name: mod.name })}
            title={t(label, { name: mod.name })}
          >
            <Icon size={size} />
          </button>
        ))}
      </div>
      <ModArtwork mod={pack} />
      <div className="profile-mod-copy">
        <strong title={mod.name}>{mod.name}</strong>
        {!isGitVersion(mod.version) && <span>{t("Versión")} {mod.version}</span>}
      </div>
      <ModSwitch name={mod.name} enabled={mod.enabled} disabled={locked} onToggle={onToggle} />
      <button type="button" className="profile-remove-mod" disabled={busy}
        title={t("Quitar del perfil")} aria-label={t("Quitar del perfil") + ": " + mod.name}
        onClick={onRemove}><Trash2 size={15} /></button>
    </div>
    {clashes.length > 0 && <ul className="profile-mod-clashes">
      {clashes.map((clash, index) => (
        <li key={index}>
          <TriangleAlert size={15} aria-hidden="true" />
          <span>{clash.files === clash.total
            ? t("Este mod no se notará: {winner} cambia los mismos archivos y gana.", { winner: clash.winner })
            : t("{winner} gana en {files} de los {total} archivos de este mod.", { ...clash })}</span>
        </li>
      ))}
    </ul>}
    {(mod.options ?? []).length > 0 && (
      <details className="profile-mod-options">
        <summary>
          {t("Opciones")} · {(mod.options ?? []).filter((option) => option.enabled).length}/{(mod.options ?? []).length}
        </summary>
        <div className="profile-mod-option-list">
          {(mod.options ?? []).map((option) => (
            <label key={option.id}>
              <input
                type="checkbox"
                checked={option.enabled}
                disabled={locked}
                onChange={(event) => onToggleOption(option.id, event.currentTarget.checked)}
              />
              <span>
                <strong>{option.name}</strong>
                <small>{t("Cambios: {count}", { count: option.operationCount })}</small>
              </span>
            </label>
          ))}
        </div>
      </details>
    )}
    </div>
  );
}
