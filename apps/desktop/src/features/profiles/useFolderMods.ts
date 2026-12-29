import { useEffect, useRef, useState } from "react";
import { loadFolderMods } from "../../api/profiles";
import type { FolderMod, ProductSlot } from "../../types";
import { checkedInstallations } from "../installations/products";
import type { GameLaunch } from "../play/useGameLaunch";
import { folderModsGame, folderModsProduct, needsFirstProfile } from "./folderMods";
import type { ModProfiles } from "./useModProfiles";

/** The mods that the player put in the folder of the game, by installation. */
export function useFolderMods(products: ProductSlot[], profiles: ModProfiles, launch: GameLaunch) {
  const [found, setFound] = useState<Record<string, FolderMod[]>>({});
  const created = useRef(false);
  const product = products.find((item) => item.id === folderModsProduct.id);
  const folders = JSON.stringify(product ? checkedInstallations(product).map((item) => item.root) : []);
  const playing = launch.pending !== null;

  useEffect(() => {
    if (playing) return;
    const roots = JSON.parse(folders) as string[];
    let current = true;
    const read = () => void Promise.all(roots.map(async (root) => [root, await loadFolderMods(root)] as const))
      .then((all) => { if (current) setFound(Object.fromEntries(all)); })
      .catch(() => { /* Play explains what is wrong with the folder. */ });
    read();
    // The player could have copied another mod meanwhile.
    window.addEventListener("focus", read);
    return () => {
      current = false;
      window.removeEventListener("focus", read);
    };
  }, [folders, playing]);

  const isNeeded = profiles.loaded && !launch.locked && needsFirstProfile(
    Object.values(found).flat(), profiles.all, profiles.hasChosen(folderModsGame));
  useEffect(() => {
    if (!isNeeded || created.current) return;
    created.current = true;
    void profiles.create(folderModsProduct, folderModsGame);
  }, [isNeeded, profiles]);

  return found;
}
