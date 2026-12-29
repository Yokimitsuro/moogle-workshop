import { t } from "../../i18n";
import { ModArtwork } from "../mods/ModArtwork";
import type { FolderMod } from "../../types";
import { ModSwitch } from "./ModSwitch";

/** The mods that the player copied to the game. A profile only turns them on or off. */
export function FolderModList({ mods, locked, onToggle }: {
  mods: FolderMod[];
  locked: boolean;
  onToggle: (folder: string, enabled: boolean) => void;
}) {
  if (!mods.length) return null;
  return (
    <div className="profile-mod-list profile-folder-mods">
      <p className="profile-order-hint">
        <strong>{t("En la carpeta del juego")}</strong>{" "}
        {t("Los pusiste tú. Aquí eliges cuáles usa este perfil; sus archivos no cambian.")}
      </p>
      {mods.map((mod) => (
        <div key={mod.folder} className={"profile-mod-entry " + (mod.enabled ? "" : "off")}>
          <div className="profile-mod-row">
            <ModArtwork source={null} />
            <div className="profile-mod-copy">
              <strong title={mod.folder}>{mod.name}</strong>
              {mod.author && <span>{mod.author}</span>}
            </div>
            <ModSwitch name={mod.name} enabled={mod.enabled} disabled={locked}
              onToggle={() => onToggle(mod.folder, !mod.enabled)} />
          </div>
        </div>
      ))}
    </div>
  );
}
