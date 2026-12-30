import { invoke } from "@tauri-apps/api/core";
import type { Catalog, CatalogDetails } from "../types";
import { isDesktopRuntime } from "./runtime";

export async function getModCatalog(refresh: boolean): Promise<Catalog> {
  if (!isDesktopRuntime()) return { mods: [], complete: true };
  return invoke<Catalog>("mod_catalog", { refresh });
}

export async function getCatalogDetails(repository: string): Promise<CatalogDetails> {
  if (!isDesktopRuntime()) return { icon: null, importable: true };
  return invoke<CatalogDetails>("mod_catalog_details", { repository });
}

export async function openCatalogMod(repository: string): Promise<void> {
  if (isDesktopRuntime()) await invoke("open_catalog_mod", { repository });
}

export async function openNexusMods(game: string, text: string): Promise<void> {
  if (isDesktopRuntime()) await invoke("open_nexus_mods", { game, text });
}
