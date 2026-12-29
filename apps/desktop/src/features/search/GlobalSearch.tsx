import { useEffect, useMemo, useRef, useState } from "react";
import { Boxes, Gamepad2, Search, SlidersHorizontal, X } from "lucide-react";
import { buildSearchIndex, searchLocal, type SearchEntry, type SearchTarget } from "./localSearch";
import { t } from "../../i18n";
import type { FolderMod, ModSummary, ProductSlot, ProfileSummary } from "../../types";

export function GlobalSearch({ products, mods, folderMods, profiles, onNavigate }: {
  products: ProductSlot[]; mods: ModSummary[]; folderMods: FolderMod[]; profiles: ProfileSummary[]; onNavigate: (target: SearchTarget) => void;
}) {
  const [open, setOpen] = useState(false);
  const index = useMemo(() => buildSearchIndex(products, mods, profiles, folderMods), [products, mods, profiles, folderMods]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.repeat || event.isComposing || document.hidden || !document.hasFocus()) return;
      if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === "k") {
        const modal = document.querySelector("dialog[open]");
        if (modal && !modal.hasAttribute("data-search-dialog")) return;
        if (document.querySelector("[data-controller-popover]")) return;
        event.preventDefault();
        setOpen(true);
        document.querySelector<HTMLInputElement>("[data-search-input]")?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  return <>
    <button type="button" className="search-shell" aria-haspopup="dialog" aria-expanded={open}
      aria-keyshortcuts="Control+k Meta+k" onClick={() => setOpen(true)}>
      <Search size={17} /><span>{t("Buscar juegos, mods y perfiles…")}</span><kbd>Ctrl K</kbd>
    </button>
    {open && <SearchDialog index={index} onClose={() => setOpen(false)} onSelect={(target) => {
      setOpen(false); onNavigate(target);
    }} />}
  </>;
}

function SearchDialog({ index, onClose, onSelect }: {
  index: SearchEntry[]; onClose: () => void; onSelect: (target: SearchTarget) => void;
}) {
  const [query, setQuery] = useState("");
  const dialog = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const resultsContainer = useRef<HTMLDivElement>(null);
  const { total, results } = useMemo(() => searchLocal(index, query), [index, query]);
  useEffect(() => { resultsContainer.current?.scrollTo({ top: 0 }); }, [query]);
  useEffect(() => {
    const origin = document.activeElement;
    const element = dialog.current;
    element?.showModal();
    input.current?.focus();
    return () => {
      element?.close();
      if (origin instanceof HTMLElement && origin.isConnected) origin.focus({ preventScroll: true });
    };
  }, []);
  const labels = { game: t("Juego"), mod: t("Mod"), "folder-mod": t("Mod"), profile: t("Perfil") };
  return <dialog ref={dialog} className="local-search-dialog" data-controller-dialog data-search-dialog
    aria-labelledby="local-search-title" onCancel={(event) => { event.preventDefault(); onClose(); }}
    onClick={(event) => { if (event.target === event.currentTarget) {
      const rect = event.currentTarget.getBoundingClientRect();
      if (event.clientX < rect.left || event.clientX > rect.right || event.clientY < rect.top || event.clientY > rect.bottom) onClose();
    } }}>
    <header><h2 id="local-search-title">{t("Buscar en Moogle Workshop")}</h2>
      <button type="button" className="icon-button" data-close-search onClick={onClose} aria-label={t("Cerrar")}><X size={18} /></button>
    </header>
    <label className="search-input-label">
      <Search size={18} aria-hidden="true" /><span className="sr-only">{t("Buscar juegos, mods y perfiles…")}</span>
      <input ref={input} data-search-input autoFocus value={query} maxLength={256} autoComplete="off" spellCheck={false}
        placeholder={t("Buscar juegos, mods y perfiles…")} onChange={(event) => setQuery(event.target.value)}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === "ArrowDown") {
            event.preventDefault(); event.stopPropagation();
            resultsContainer.current?.querySelector<HTMLButtonElement>("button")?.focus();
          } else if (event.key === "Enter" && results[0]) { event.preventDefault(); onSelect(results[0].target); }
        }} />
    </label>
    <p className="search-hint">{t("Solo contenido local. Seleccionar un resultado no inicia juegos ni cambia perfiles.")}</p>
    <div ref={resultsContainer} className="search-results">
      {results.map((entry) => <button type="button" key={entry.key} onClick={() => onSelect(entry.target)}>
        {entry.target.kind === "game" ? <Gamepad2 size={20} /> : entry.target.kind !== "profile" ? <Boxes size={20} /> : <SlidersHorizontal size={20} />}
        <span><strong>{entry.title}</strong><small>{entry.subtitle}</small></span>
        <em>{labels[entry.target.kind]}</em>
      </button>)}
      {!results.length && <p>{t("No hay resultados. Prueba otro nombre.")}</p>}
    </div>
    <p className="search-hint" role="status">{t("{shown} de {total} resultados", { shown: results.length, total })}</p>
  </dialog>;
}
