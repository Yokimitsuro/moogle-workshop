import { useEffect, useRef } from "react";
import { Check, Plus, Trash2 } from "lucide-react";
import { compatibleVariant, profilesUsingRelease } from "./gameScope";
import { t } from "./i18n";
import { explainError } from "./nativeErrors";
import type { ModSummary, ProfileSummary } from "./types";

export function ProfileModPicker({ profile, mods, busy, error, onAssign, onClose, onBrowse }: {
  profile: ProfileSummary; mods: ModSummary[]; busy: boolean; error: string | null;
  onAssign: (mod: ModSummary) => void; onClose: () => void; onBrowse: () => void;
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
  useEffect(() => {
    if (!busy && (document.activeElement === document.body || document.activeElement === dialog.current ||
      (document.activeElement instanceof HTMLButtonElement && document.activeElement.disabled))) {
      dialog.current?.querySelector<HTMLButtonElement>("button:not([disabled])")?.focus();
    }
  }, [busy, profile]);
  const compatible = mods.filter((mod) => compatibleVariant(mod, profile));
  return <dialog ref={dialog} className="profile-launch-dialog mod-profile-dialog" data-controller-dialog
    aria-labelledby="profile-mod-picker-title" onCancel={(event) => { event.preventDefault(); if (!busy) onClose(); }}>
    <h2 id="profile-mod-picker-title">{t("Añadir mods")}</h2>
    <p><strong>{profile.name}</strong></p>
    <div className="mod-profile-choices">
      {compatible.map((mod) => {
        const assigned = profile.mods.find((selection) => selection.id === mod.id);
        return <div className="mod-profile-choice" key={mod.id + "@" + mod.version}>
          <div><strong>{mod.name}</strong><small>{mod.version}</small>
            {assigned && assigned.version !== mod.version && <small>{t("Ya contiene otra versión de este mod.")}</small>}
          </div>
          <button type="button" className="secondary-button" disabled={busy || !!assigned}
            aria-label={t("Añadir") + ": " + mod.name} onClick={() => onAssign(mod)}>
            {assigned ? <Check size={15} /> : <Plus size={15} />}{assigned ? t("Añadido") : t("Añadir")}
          </button>
        </div>;
      })}
      {!compatible.length && <p>{t("No hay mods compatibles importados. Añádelos desde Mis mods o mediante URL.")}</p>}
    </div>
    {error && <p className="mod-action-error" role="alert">{explainError(error)}</p>}
    <div className="profile-launch-actions">
      <button type="button" className="secondary-button" disabled={busy} onClick={onBrowse}>{t("Mis mods")}</button>
      <button type="button" className="secondary-button" autoFocus disabled={busy} onClick={onClose}>{t("Cerrar")}</button>
    </div>
  </dialog>;
}

export function ModProfileActions({ kind, mod, profiles, busy, error, onAssign, onRemove, onClose }: {
  kind: "assign" | "remove"; mod: ModSummary; profiles: ProfileSummary[]; busy: boolean;
  error: string | null; onAssign: (profile: ProfileSummary) => void;
  onRemove: () => void; onClose: () => void;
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
  useEffect(() => {
    if (busy) return;
    const focused = document.activeElement;
    if (focused === document.body || focused === dialog.current || (focused instanceof HTMLButtonElement && focused.disabled)) {
      dialog.current?.querySelector<HTMLButtonElement>("button:not([disabled])")?.focus();
    }
  }, [busy, profiles]);
  const compatible = profiles.filter((profile) => compatibleVariant(mod, profile));
  const affected = profilesUsingRelease(profiles, mod);
  return <dialog ref={dialog} className="profile-launch-dialog mod-profile-dialog" data-controller-dialog
    aria-labelledby="mod-action-title" onCancel={(event) => { event.preventDefault(); if (!busy) onClose(); }}>
    <h2 id="mod-action-title">{kind === "assign" ? t("Añadir a perfiles") : t("Borrar de la biblioteca")}</h2>
    <p><strong>{mod.name}</strong></p>
    {kind === "assign" ? <>
      <p>{t("Puedes añadir este mod a varios perfiles compatibles.")}</p>
      <div className="mod-profile-choices">
        {compatible.map((profile) => {
          const assigned = profile.mods.find((item) => item.id === mod.id);
          return <div className="mod-profile-choice" key={profile.id}>
            <div><strong>{profile.name}</strong>
              {assigned && assigned.version !== mod.version && <small>{t("Ya contiene otra versión de este mod.")}</small>}
            </div>
            <button type="button" className="secondary-button" disabled={busy || !!assigned}
              onClick={() => onAssign(profile)} aria-label={t("Añadir") + ": " + profile.name}>
              {assigned ? <Check size={15} /> : <Plus size={15} />}{assigned ? t("Añadido") : t("Añadir")}
            </button>
          </div>;
        })}
        {!compatible.length && <p>{t("No hay perfiles compatibles. Crea uno en Perfiles.")}</p>}
      </div>
    </> : <>
      <p>{affected.length ? t("Este mod se quitará de los siguientes perfiles:") : t("Este mod no está vinculado a ningún perfil.")}</p>
      {!!affected.length && <ul className="mod-profile-affected">{affected.map((profile) => <li key={profile.id}>{profile.name}</li>)}</ul>}
      <p>{t("Se borrará la copia que guarda Moogle Workshop. Tu archivo original y los archivos del juego se conservan.")}</p>
    </>}
    {error && <p className="mod-action-error" role="alert">{explainError(error)}</p>}
    <div className="profile-launch-actions">
      <button type="button" autoFocus className="secondary-button" disabled={busy} onClick={onClose}>{t("Cerrar")}</button>
      {kind === "remove" && <button type="button" className="danger-button" disabled={busy} onClick={onRemove}>
        <Trash2 size={15} />{t("Borrar de la biblioteca")}
      </button>}
    </div>
  </dialog>;
}
