import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { invokeImport, type ImportOperation } from "../features/sources/importOperation";
import { t } from "../i18n";
import { isDesktopRuntime } from "./runtime";

export interface ModsFolder {
  folder: string;
  /** Chosen by the player, instead of the usual one. */
  chosen: boolean;
  size: number;
}

export async function loadModsFolder(): Promise<ModsFolder | null> {
  return isDesktopRuntime() ? invoke<ModsFolder>("mods_folder") : null;
}

export async function chooseModsFolder(): Promise<string | null> {
  const selected = await open({ directory: true, multiple: false, title: t("Elige dónde guardar los mods") });
  return typeof selected === "string" ? selected : null;
}

/** Moves the mods too. Without a folder, they go back to the usual one. */
export function moveModsFolder(folder: string | null, operation: ImportOperation): Promise<ModsFolder> {
  return invokeImport<ModsFolder>("move_mods_folder", { folder }, operation);
}

export async function openModsFolder(): Promise<void> {
  await invoke("open_mods_folder");
}
