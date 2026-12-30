import { Trash2, TriangleAlert } from "lucide-react";
import { t } from "../../i18n";
import { ModArtwork } from "../mods/ModArtwork";
import type { ClashNote } from "./modClashes";
import type { ModMoveDirection } from "./modOrder";
import { ModSwitch } from "./ModSwitch";
import { PriorityControls } from "./PriorityControls";
import type { ModSummary, ProfileModSummary } from "../../types";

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
      <PriorityControls name={mod.name} first={first} last={last} locked={locked} onMove={onMove} />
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
