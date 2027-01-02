import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { t } from "../i18n";
import type { ComputerSaves, CopyTarget, SaveFile, SaveSection, SlotPlace } from "../types";
import { isDesktopRuntime } from "./runtime";

/** The player says that the cloud of Steam is off for the collection of this game. */
export async function noteSteamCloudOff(gameId: string): Promise<void> {
  await invoke("note_steam_cloud_off", { gameId });
}

/** Opens the window of Steam that has the switch of the cloud. */
export async function openSteamProperties(gameId: string): Promise<void> {
  await invoke("open_steam_properties", { gameId });
}

export async function openSavesFolder(): Promise<void> {
  if (isDesktopRuntime()) await invoke("open_saves_folder");
}

/** `roots` are the folders of the games. */
export async function findSaves(roots: string[]): Promise<ComputerSaves> {
  return isDesktopRuntime() ? invoke<ComputerSaves>("find_saves", { roots }) : { saves: [], problems: [] };
}

/** A memory card, or the folder of a save. Null when nothing was chosen. */
export async function chooseSaves(what: "file" | "folder"): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  const directory = what === "folder";
  const title = directory ? t("Elige la carpeta de la partida") : t("Elige el archivo de la partida");
  const path = await open({ directory, multiple: false, title });
  return typeof path === "string" ? path : null;
}

/** The copy of a Nintendo Switch has a file for each game. The other ones have all in one. */
export async function openSaves(path: string): Promise<SaveFile[]> {
  return invoke<SaveFile[]>("open_saves", { path });
}

export async function getSaveSections(place: SlotPlace): Promise<SaveSection[]> {
  return invoke<SaveSection[]>("save_sections", { place });
}

/** `changes` has the new values by the id of their field. Returns the file as it is now. */
export async function changeSave(place: SlotPlace, changes: Record<string, number>): Promise<SaveFile> {
  return invoke<SaveFile>("change_save", { place, changes });
}

/** Returns the file `to` as it is now. `replaced` is the mark of the save that is lost. */
export async function copySave(
  place: SlotPlace, to: string, target: CopyTarget, replaced: string | null,
): Promise<SaveFile> {
  return invoke<SaveFile>("copy_save", { place, to, target, replaced });
}

/** Asks where to write a save in a file for itself. False when nothing was chosen. */
export async function exportSave(place: SlotPlace, fileName: string): Promise<boolean> {
  const to = await save({ title: t("Guardar la partida"), defaultPath: fileName });
  if (to) await invoke("export_save", { place, to });
  return to !== null;
}

/** Gives back what was there before the last change. */
export async function undoSave(path: string): Promise<SaveFile> {
  return invoke<SaveFile>("undo_save", { path });
}
