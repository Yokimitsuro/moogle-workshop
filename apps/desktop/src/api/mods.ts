import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { invokeImport, type ImportOperation } from "../features/sources/importOperation";
import { t } from "../i18n";
import type { LibraryState, ModSummary, OutdatedMod } from "../types";
import { isDesktopRuntime } from "./runtime";

export async function chooseModPackage(): Promise<string | null> {
  if (!isDesktopRuntime()) {
    return null;
  }
  const selected = await open({
    directory: false,
    multiple: false,
    title: t("Importa un paquete o archivo de mod"),
    filters: [
      {
        name: "Mod package, legacy archive, or Unreal PAK",
        extensions: [
          "khmod",
          "zip",
          "pak",
          "kh1pcpatch",
          "kh2pcpatch",
          "compcpatch",
          "bbspcpatch",
          "dddpcpatch",
          "days",
        ],
      },
    ],
  });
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

export async function loadOutdatedMods(): Promise<OutdatedMod[]> {
  return isDesktopRuntime() ? invoke<OutdatedMod[]>("outdated_mods") : [];
}

export async function updateMod(mod: OutdatedMod, operation: ImportOperation): Promise<LibraryState> {
  return invokeImport<LibraryState>("update_mod", { modId: mod.id, version: mod.version }, operation);
}
