import { invoke } from "@tauri-apps/api/core";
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
