import { Download, Plus, RefreshCw, X } from "lucide-react";
import type { ReactNode } from "react";
import { t } from "../../i18n";
import { searchTargetKey } from "../search/localSearch";
import { gamesOfMod } from "./gameScope";
import { ModArtwork } from "./ModArtwork";
import { ModGameBadges } from "./ModGameBadges";
import { useModPresentation } from "./useModPresentation";
import { useVisibleMod } from "./useVisibleMod";
import type { ModSummary } from "../../types";

export function ModRow({
  mod,
  selected,
  onSelect,
  busy,
  update,
  favorite,
  onAssign,
  onRemove,
}: {
  mod: ModSummary;
  selected: boolean;
  onSelect: () => void;
  busy: boolean;
  /** Only when there is a newer version. */
  update?: { running: boolean; disabled: boolean; start: () => void } | undefined;
  /** The button to mark it. */
  favorite: ReactNode;
  onAssign: () => void;
  onRemove: () => void;
}) {
  const { ref, visible } = useVisibleMod();
  const { data: presentation } = useModPresentation(mod, false, visible);
  return (
    <article className={"mod-row " + (selected ? "selected" : "")} onMouseEnter={onSelect} onFocusCapture={onSelect}
      data-search-target={searchTargetKey({ kind: "mod", modId: mod.id, version: mod.version })}>
      <button className="mod-select" type="button" onClick={onSelect}
        aria-label={t("Ver detalles de {name}", { name: mod.name })} aria-pressed={selected}>
      <ModArtwork source={presentation.icon} />
      <div className="mod-main">
        <div ref={ref}>
        <strong className="mod-title">{mod.name}</strong>
        <p>{mod.authors.join(", ")}</p>
        <ModGameBadges games={gamesOfMod(mod)} />
        <p className="mod-description-excerpt">{presentation.description}</p>
        </div>
      </div>
      </button>
      <div className="mod-actions">
      {update && <button className="primary-button" type="button" disabled={busy || update.disabled}
        aria-busy={update.running} onClick={update.start} title={t("Hay una versión nueva")}>
        {update.running ? <RefreshCw className="spinning" size={15} /> : <Download size={15} />}
        {update.running ? t("Actualizando…") : t("Actualizar")}
      </button>}
      <button
        className="secondary-button"
        type="button"
        onClick={onAssign}
        disabled={busy || update?.running}
      >
        <Plus size={15} />
        {t("Añadir a perfiles")}
      </button>
      </div>
      <div className="mod-corner">
        <button
          className="remove-mod"
          type="button"
          disabled={busy || update?.running}
          onClick={onRemove}
          aria-label={t("Quitar ") + mod.name}
          title={t("Quitar de la biblioteca")}
        >
          <X size={16} />
        </button>
        {favorite}
      </div>
    </article>
  );
}
