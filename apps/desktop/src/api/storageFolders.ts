import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { invokeImport, type ImportOperation } from "../features/sources/importOperation";
import { isDesktopRuntime } from "./runtime";

export type StoredThings = "mods" | "tools";

export interface StorageFolder {
  folder: string;
  /** Chosen by the player, instead of the usual one. */
  chosen: boolean;
  size: number;
}

/** Null where there is nothing to keep, as with the tools on a Mac. */
export async function loadStorageFolder(things: StoredThings): Promise<StorageFolder | null> {
  return isDesktopRuntime() ? invoke<StorageFolder | null>(`${things}_folder`) : null;
}

export async function chooseStorageFolder(title: string): Promise<string | null> {
  const selected = await open({ directory: true, multiple: false, title });
  return typeof selected === "string" ? selected : null;
}

/** Moves the files too. Without a folder, they go back to the usual one. */
export function moveStorageFolder(
  things: StoredThings, folder: string | null, operation: ImportOperation,
): Promise<StorageFolder> {
  return invokeImport<StorageFolder>(`move_${things}_folder`, { folder }, operation);
}

export async function openStorageFolder(things: StoredThings): Promise<void> {
  await invoke(`open_${things}_folder`);
}
