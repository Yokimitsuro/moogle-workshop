import { t } from "../../i18n";
import { ModArtwork } from "../mods/ModArtwork";
import type { FolderMod } from "../../types";
import type { ModMoveDirection } from "./modOrder";
import { ModSwitch } from "./ModSwitch";
import { PriorityControls } from "./PriorityControls";

/** A mod that the player copied to the game. A profile only turns it on or off and moves it. */
export function FolderModEntry({ mod, first, last, locked, onMove, onToggle }: {
  mod: FolderMod;
  first: boolean;
  last: boolean;
  locked: boolean;
  onMove: (button: HTMLButtonElement, direction: ModMoveDirection) => void;
  onToggle: () => void;
}) {
  return (
    <div className={"profile-mod-entry " + (mod.enabled ? "" : "off")}>
      <div className="profile-mod-row">
        <PriorityControls name={mod.name} first={first} last={last} locked={locked} onMove={onMove} />
        <ModArtwork source={null} />
        <div className="profile-mod-copy">
          <strong title={mod.folder}>{mod.name}</strong>
          <span>{[t("En la carpeta del juego"), mod.author].filter(Boolean).join(" · ")}</span>
        </div>
        <ModSwitch name={mod.name} enabled={mod.enabled} disabled={locked} onToggle={onToggle} />
      </div>
    </div>
  );
}
