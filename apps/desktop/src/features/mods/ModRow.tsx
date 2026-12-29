import { Plus, X } from "lucide-react";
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
  onAssign,
  onRemove,
}: {
  mod: ModSummary;
  selected: boolean;
  onSelect: () => void;
  busy: boolean;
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
      <button
        className="secondary-button"
        type="button"
        onClick={onAssign}
        disabled={busy}
      >
        <Plus size={15} />
        {t("Añadir a perfiles")}
      </button>
      <button
        className="remove-mod"
        type="button"
        disabled={busy}
        onClick={onRemove}
        aria-label={t("Quitar ") + mod.name}
        title={t("Quitar de la biblioteca")}
      >
        <X size={16} />
      </button>
    </article>
  );
}
