import { ArrowDown, ArrowUp, ChevronsDown, ChevronsUp, Trash2 } from "lucide-react";
import { t } from "../../i18n";
import { ModArtwork } from "../mods/ModArtwork";
import type { ModMoveDirection } from "./modOrder";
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
  mod, pack, first, last, busy, locked, onMove, onToggle, onToggleOption, onRemove,
}: {
  mod: ProfileModSummary;
  /** The imported package, for its picture. */
  pack: ModSummary | undefined;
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
      <button
        className={"power-button " + (mod.enabled ? "enabled" : "")}
        type="button"
        disabled={locked}
        onClick={onToggle}
        aria-label={
          (mod.enabled ? t("Desactivar ") : t("Activar ")) + mod.name
        }
      >
        <i aria-hidden="true" />
        {mod.enabled ? t("Activo") : t("Inactivo")}
      </button>
      <button type="button" className="profile-remove-mod" disabled={busy}
        title={t("Quitar del perfil")} aria-label={t("Quitar del perfil") + ": " + mod.name}
        onClick={onRemove}><Trash2 size={15} /></button>
    </div>
    {(mod.options ?? []).length > 0 && (
      <details className="profile-mod-options">
        <summary>
          {t("Componentes opcionales")} · {(mod.options ?? []).filter((option) => option.enabled).length}/{(mod.options ?? []).length}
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
                <small>{t("{count} cambios", { count: option.operationCount })}</small>
              </span>
            </label>
          ))}
        </div>
      </details>
    )}
    </div>
  );
}
