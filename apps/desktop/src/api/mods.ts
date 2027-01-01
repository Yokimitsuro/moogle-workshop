import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { invokeImport, type ImportOperation } from "./operations";
import { t } from "../i18n";
import { modExtensions } from "../shared/modFiles";
import type { LibraryState, ModFilePage, ModPresentation, ModSummary, NewModVersions, OutdatedMod } from "../types";
import { isDesktopRuntime } from "./runtime";

export function chooseModPackage(): Promise<string | null> {
  return chooseFile(t("Importa un paquete o archivo de mod"), "Mod package, legacy archive, or Unreal PAK",
    modExtensions.map((extension) => extension.slice(1)));
}

export function chooseSeed(): Promise<string | null> {
  return chooseFile(t("Elige el archivo de tu seed"), "Archipelago", ["zip"]);
}

async function chooseFile(title: string, name: string, extensions: string[]): Promise<string | null> {
  if (!isDesktopRuntime()) {
    return null;
  }
  const selected = await open({ directory: false, multiple: false, title, filters: [{ name, extensions }] });
  return typeof selected === "string" ? selected : null;
}

export async function loadModLibrary(): Promise<ModSummary[]> {
  if (!isDesktopRuntime()) {
    return [];
  }
  return invoke<ModSummary[]>("load_mod_library");
}

export async function importModPackage(path: string, operation: ImportOperation): Promise<ModSummary> {
  return invokeImport<ModSummary>("import_mod_package", { path }, operation);
}

export async function removeModPackage(
  modId: string,
  version: string,
  confirmedProfileIds: string[],
): Promise<LibraryState> {
  return invoke("remove_mod_package", { modId, version, confirmedProfileIds });
}

export async function checkModVersions(): Promise<NewModVersions> {
  return isDesktopRuntime() ? invoke<NewModVersions>("check_mod_versions") : { outdated: [], unanswered: 0 };
}

export async function updateMod(mod: OutdatedMod, operation: ImportOperation): Promise<LibraryState> {
  return invokeImport<LibraryState>("update_mod", { modId: mod.id, version: mod.version }, operation);
}

export async function getModPresentation(mod: ModSummary, includePreviews: boolean): Promise<ModPresentation | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<ModPresentation>("get_mod_presentation", { modId: mod.id, version: mod.version, includePreviews });
}

/** The files that a mod changes, one page at a time. */
export function getModFiles(modId: string, version: string, offset: number): Promise<ModFilePage> {
  return invoke<ModFilePage>("get_mod_files", { modId, version, offset });
}

/** Opens in the browser the repository that a mod came from. */
export async function openModRepository(modId: string, version: string): Promise<void> {
  await invoke("open_mod_repository", { modId, version });
}
