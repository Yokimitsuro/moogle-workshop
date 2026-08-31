import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown, Play, SlidersHorizontal } from "lucide-react";
import { t } from "./i18n";
import type { ProfileSummary } from "./types";

export function GameProfilePicker({ gameName, profiles, selected, disabled, onSelect }: {
  gameName: string; profiles: ProfileSummary[]; selected: ProfileSummary | null;
  disabled: boolean; onSelect: (id: string | null) => void;
}) {
  const trigger = useRef<HTMLButtonElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const menuId = useId();
  const [open, setOpen] = useState(false);
  const [position, setPosition] = useState({ left: 0, top: 0, width: 0, maxHeight: 280 });
  function close(restoreFocus = true) {
    setOpen(false);
    if (restoreFocus) trigger.current?.focus({ preventScroll: true });
  }
  useLayoutEffect(() => {
    if (!open) return;
    const anchor = trigger.current?.getBoundingClientRect();
    if (!anchor) return;
    const width = Math.min(anchor.width, window.innerWidth - 24);
    const below = window.innerHeight - anchor.bottom - 18;
    const above = anchor.top - 18;
    const placeAbove = below < 180 && above > below;
    const maxHeight = Math.max(80, Math.min(280, placeAbove ? above : below));
    const height = Math.min(popup.current?.scrollHeight ?? maxHeight, maxHeight);
    setPosition({ width, maxHeight,
      left: Math.max(12, Math.min(anchor.left, window.innerWidth - width - 12)),
      top: placeAbove ? Math.max(12, anchor.top - height - 6) : anchor.bottom + 6 });
    const onPointerDown = (event: PointerEvent) => {
      if (event.target instanceof Node && !popup.current?.contains(event.target) && !trigger.current?.contains(event.target)) setOpen(false);
    };
    const onViewportChange = (event: Event) => {
      if (event.target instanceof Node && popup.current?.contains(event.target)) return;
      setOpen(false);
      trigger.current?.focus({ preventScroll: true });
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("resize", onViewportChange);
    window.addEventListener("scroll", onViewportChange, true);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("resize", onViewportChange);
      window.removeEventListener("scroll", onViewportChange, true);
    };
  }, [open]);
  useLayoutEffect(() => {
    if (open && position.width) popup.current?.querySelector<HTMLButtonElement>('[aria-checked="true"]')?.focus({ preventScroll: true });
  }, [open, position]);
  function select(id: string | null) {
    if (disabled) return;
    onSelect(id);
    close();
  }
  const label = selected?.name ?? t("Sin perfil");
  return <div className="game-profile-picker">
    <button ref={trigger} type="button" className="game-profile-trigger" disabled={disabled || !profiles.length}
      aria-haspopup="menu" aria-expanded={open} aria-controls={open ? menuId : undefined}
      aria-label={t("Perfil para {game}", { game: gameName }) + ": " + label}
      title={profiles.length ? label : t("Todavía no hay perfiles para este juego.")}
      onClick={() => setOpen((value) => !value)}>
      <SlidersHorizontal size={15} /><span>{label}</span><ChevronDown size={15} />
    </button>
    {open && createPortal(<div ref={popup} id={menuId} className="game-profile-menu" data-controller-popover
      style={{ ...position, width: position.width || trigger.current?.getBoundingClientRect().width,
        visibility: position.width ? "visible" : "hidden" }}
      onBlur={(event) => {
        if (event.relatedTarget instanceof Node && !event.currentTarget.contains(event.relatedTarget)
          && event.relatedTarget !== trigger.current) setOpen(false);
      }}>
      <div className="game-profile-menu-label">{t("Perfil para jugar")}</div>
      <div role="menu" aria-label={t("Perfil para {game}", { game: gameName })}>
        <button type="button" role="menuitemradio" disabled={disabled} aria-checked={!selected} onClick={() => select(null)}>
          <span>{t("Sin perfil")}</span>{!selected && <Check size={15} />}
        </button>
        {profiles.map((profile) => <button type="button" role="menuitemradio" key={profile.id} disabled={disabled}
          aria-checked={selected?.id === profile.id} onClick={() => select(profile.id)} title={profile.name}>
          <span>{profile.name}</span>{selected?.id === profile.id && <Check size={15} />}
        </button>)}
      </div>
      <button className="game-profile-menu-close" type="button" data-close-profile-picker onClick={() => close()}>{t("Cancelar")}</button>
    </div>, document.body)}
  </div>;
}

export function ProfileLaunchConfirmation({ profile, gameName, onCancel, onConfirm }: {
  profile: ProfileSummary; gameName: string; onCancel: () => void; onConfirm: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const origin = document.activeElement;
    const element = dialog.current;
    element?.showModal();
    return () => {
      element?.close();
      if (origin instanceof HTMLElement && origin.isConnected) origin.focus({ preventScroll: true });
    };
  }, []);
  return <dialog ref={dialog} className="profile-launch-dialog" data-controller-dialog
    aria-labelledby="profile-launch-title" aria-describedby="profile-launch-note"
    onCancel={(event) => { event.preventDefault(); onCancel(); }}>
    <h2 id="profile-launch-title">{gameName}</h2>
    <p>{t("Perfil para jugar")}: <strong>{profile.name}</strong></p>
    <p id="profile-launch-note">{t("Este perfil se recordará, pero sus mods todavía no se aplican al juego. Se abrirá la instalación tal como está.")}</p>
    <div className="profile-launch-actions">
      <button type="button" className="secondary-button" autoFocus onClick={onCancel}>{t("Cancelar")}</button>
      <button type="button" className="play-button" onClick={onConfirm}><Play size={16} />{t("Abrir sin aplicar mods")}</button>
    </div>
  </dialog>;
}
