import { useEffect, useRef, useState, type ReactNode } from "react";
import { Pencil, Trash2, Play, Plus, RefreshCw } from "lucide-react";
import { t } from "../../i18n";
import { gameLabels } from "../../shared/gameLabels";
import { hasOwnSavedGame } from "../khmelonmix/khMelonMixGames";
import { searchTargetKey } from "../search/localSearch";
import { gameStyle } from "../themes/themes";
import { FolderModEntry } from "./FolderModEntry";
import { listedMods } from "./folderMods";
import { clashNotes } from "./modClashes";
import type { ModMoveDirection, MovedMod } from "./modOrder";
import { ProfileModEntry } from "./ProfileModEntry";
import { ProfilePlanDetails } from "./preview/ProfilePlanDetails";
import { useModClashes } from "./useModClashes";
import type { FolderMod, ModSummary, ProfileSummary } from "../../types";

export function ProfileCard({
  profile,
  packages,
  folderMods,
  active,
  modsSupported,
  onAddMods,
  busy,
  launching,
  canPlay,
  installationChoice,
  onPlay,
  onActivate,
  onToggle,
  onToggleOption,
  onToggleFolderMod,
  onMove,
  onRename,
  onDelete,
  onRemoveMod,
}: {
  profile: ProfileSummary;
  packages: ModSummary[];
  /** The ones that the player put in the folder of the game. */
  folderMods: FolderMod[];
  active: boolean;
  modsSupported: boolean;
  onAddMods: () => void;
  busy: boolean;
  launching: boolean;
  canPlay: boolean;
  installationChoice: ReactNode;
  onPlay: () => void;
  onActivate: () => void;
  onToggle: (modId: string, enabled: boolean) => void;
  onToggleOption: (modId: string, optionId: string, enabled: boolean) => void;
  onToggleFolderMod: (folder: string, enabled: boolean) => void;
  /** `folders` are the shown mods of the folder, in their order. */
  onMove: (moved: MovedMod, direction: ModMoveDirection, folders: string[]) => void;
  onRename: (name: string) => void;
  onDelete: () => void;
  onRemoveMod: (modId: string) => void;
}) {
  const [editing, setEditing] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [draftName, setDraftName] = useState(profile.name);
  const ownSavedGame = hasOwnSavedGame(profile);
  const allMods = listedMods(profile, folderMods);
  const enabledCount = [...profile.mods, ...folderMods].filter((mod) => mod.enabled).length;
  const clashes = useModClashes(profile, packages, busy);
  const profileCard = useRef<HTMLElement>(null);
  const removingMod = useRef<string | null>(null);
  useEffect(() => {
    if (busy || !removingMod.current) return;
    const removed = !profile.mods.some((mod) => mod.id === removingMod.current);
    removingMod.current = null;
    if (removed && document.activeElement === document.body) {
      profileCard.current?.querySelector<HTMLButtonElement>("button:not([disabled])")?.focus();
    }
  }, [busy, profile.mods]);
  const movedButton = useRef<HTMLButtonElement | null>(null);
  useEffect(() => {
    if (busy || !movedButton.current) return;
    const button = movedButton.current;
    movedButton.current = null;
    if (!button.isConnected || (document.activeElement !== document.body && document.activeElement !== button)) return;
    // Native disabled buttons can lose focus during a save. Stay on the moved mod,
    // using an available control if it has just reached the first/last position.
    const target = button.disabled
      ? button.closest(".profile-mod-row")?.querySelector<HTMLButtonElement>("button:not([disabled])")
      : button;
    target?.focus({ preventScroll: true });
    target?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [busy, profile.mods]);
  function moveMod(button: HTMLButtonElement, moved: MovedMod, direction: ModMoveDirection) {
    movedButton.current = button;
    onMove(moved, direction, allMods.flatMap((mod) => "folder" in mod ? [mod.folder.folder] : []));
  }
  return (
    <article ref={profileCard} className={"profile-card " + (active ? "active" : "")} style={gameStyle(profile.gameId ?? "")}
      data-search-target={searchTargetKey({ kind: "profile", profileId: profile.id, gameId: profile.gameId })}>
      <div className="profile-card-header">
        <div>
          <span>{profile.gameId ? gameLabels[profile.gameId] ?? profile.gameId : t("Perfil antiguo de colección · crea uno por juego")}</span>
          <h3>{profile.name}</h3>
        </div>
        <button
          className={active ? "active-profile-button" : "secondary-button"}
          type="button"
          disabled={busy || active || !profile.gameId}
          onClick={onActivate}
        >
          {active ? t("En uso") : t("Usar perfil")}
        </button>
      </div>
      {allMods.length > 0 && <p className="profile-summary">{t("{enabled} de {total} mods activados", { enabled: enabledCount, total: allMods.length })}</p>}
      <div className="profile-management">
        {!editing && !confirmDelete && <>
          <button type="button" className="play-button" disabled={busy || !canPlay} onClick={onPlay}
            title={canPlay ? t("Jugar") : t("Configura y valida primero la instalación de esta colección")}>
            {launching ? <RefreshCw className="spinning" size={15} /> : <Play size={15} fill="currentColor" />}
            {t("Jugar")}
          </button>
          <button type="button" className="secondary-button"
            disabled={busy || !profile.gameId || !modsSupported}
            title={modsSupported ? t("Añadir mods") : t("Los mods de este juego llegarán más adelante.")}
            onClick={onAddMods}><Plus size={15} />{modsSupported ? t("Añadir mods") : t("Mods próximamente")}</button>
          <span className="profile-tools">
            <button type="button" className="icon-button" disabled={busy}
              aria-label={t("Renombrar") + ": " + profile.name} title={t("Renombrar")}
              onClick={() => { setDraftName(profile.name); setEditing(true); }}><Pencil size={16} /></button>
            <button type="button" className="icon-button" disabled={busy}
              aria-label={t("Borrar perfil") + ": " + profile.name} title={t("Borrar perfil")}
              onClick={() => setConfirmDelete(true)}><Trash2 size={16} /></button>
          </span>
        </>}
        {editing && <form className="profile-edit" onSubmit={(event) => {
          event.preventDefault();
          if (!draftName.trim() || busy) return;
          onRename(draftName.trim()); setEditing(false);
        }}>
          <label>{t("Nombre del perfil")}
            <input autoFocus value={draftName} maxLength={256} disabled={busy}
              onChange={(event) => setDraftName(event.target.value)} />
          </label>
          <button type="submit" className="primary-button" disabled={busy || !draftName.trim()}>{t("Guardar")}</button>
          <button type="button" className="secondary-button" disabled={busy} onClick={() => setEditing(false)}>{t("Cancelar")}</button>
        </form>}
        {confirmDelete && <div className="profile-delete-confirm" role="group" aria-label={t("Confirmar borrado de perfil")}>
          <p>{t("Se borrará este perfil. Los mods importados y los archivos del juego se conservan.")}
            {ownSavedGame && " " + t("La partida de este perfil no se borra, pero dejará de usarse.")}</p>
          <button type="button" className="danger-button" disabled={busy} onClick={() => { onDelete(); setConfirmDelete(false); }}>{t("Sí, borrar perfil")}</button>
          <button type="button" className="secondary-button" autoFocus disabled={busy} onClick={() => setConfirmDelete(false)}>{t("Cancelar")}</button>
        </div>}
      </div>
      {installationChoice}
      {!modsSupported ? (
        <p className="profile-empty-copy">
          {t("Los mods de este juego llegarán más adelante.")}
        </p>
      ) : allMods.length ? (
        <div className="profile-mod-list">
          <p className="profile-order-hint">{t("Si dos mods cambian lo mismo, gana el que esté más arriba.")}</p>
          {allMods.map((listed, index) => {
            const place = { first: index === 0, last: index === allMods.length - 1, locked: busy || !profile.gameId };
            if ("folder" in listed) {
              const { folder: mod } = listed;
              return <FolderModEntry key={"folder:" + mod.folder} mod={mod} {...place}
                onMove={(button, direction) => moveMod(button, { folder: mod.folder }, direction)}
                onToggle={() => onToggleFolderMod(mod.folder, !mod.enabled)} />;
            }
            const { package: mod } = listed;
            return <ProfileModEntry
              key={mod.id}
              mod={mod}
              pack={packages.find((item) => item.id === mod.id && item.version === mod.version)}
              clashes={clashNotes(mod.id, clashes, profile.mods)}
              busy={busy}
              {...place}
              onMove={(button, direction) => moveMod(button, { package: mod.id }, direction)}
              onToggle={() => onToggle(mod.id, !mod.enabled)}
              onToggleOption={(optionId, enabled) => onToggleOption(mod.id, optionId, enabled)}
              onRemove={() => { removingMod.current = mod.id; onRemoveMod(mod.id); }}
            />;
          })}
          {folderMods.length > 0 && <p className="profile-order-hint">
            <strong>{t("En la carpeta del juego")}</strong>{" "}
            {t("Los pusiste tú. Aquí eliges cuáles usa este perfil; sus archivos no cambian.")}
          </p>}
        </div>
      ) : (
        <p className="profile-empty-copy">
          {t("Todavía no tiene mods. Pulsa Añadir mods para elegirlos.")}
        </p>
      )}
      {ownSavedGame && <p className="profile-saved-game">
        {t("Con mods, este perfil tiene su propia partida. La primera vez es una copia de la tuya.")}
      </p>}
      <ProfilePlanDetails profile={profile} packages={packages} busy={busy} />
    </article>
  );
}
