import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { invokeImport, type ImportOperation } from "./operations";
import { t } from "../i18n";
import type {
  CreatedMod, ExtractedGame, ExtractionInfo, ModDestination, ModDetails, ModFolderReview, ModIcon, ModOptionReview, PublishedFiles,
  ReleaseModFile,
} from "../types";
import { isDesktopRuntime } from "./runtime";

/** The files of the player and their game. `root` is where the game is, if it is installed. */
export interface ModFolderSource {
  folder: string;
  game: string;
  root: string | null;
  /** For the games that are encrypted. It is never saved. */
  key: string | null;
}

export async function chooseModFolder(): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  const selected = await open({ directory: true, multiple: false, title: t("Elige la carpeta con tus archivos") });
  return typeof selected === "string" ? selected : null;
}

export async function chooseExtractionFolder(): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  const selected = await open({ directory: true, multiple: false, title: t("Elige dónde guardar los archivos del juego") });
  return typeof selected === "string" ? selected : null;
}

/** Null when the game cannot be extracted. */
export async function extractionInfo(game: string): Promise<ExtractionInfo | null> {
  return isDesktopRuntime() ? invoke<ExtractionInfo | null>("extraction_info", { game }) : null;
}

/** Puts the files of the game in a new folder inside `destination`. */
export async function extractGame(
  extraction: { game: string; root: string; destination: string; withRemastered: boolean; key: string | null },
  operation: ImportOperation,
): Promise<ExtractedGame> {
  return invokeImport<ExtractedGame>("extract_game", extraction, operation);
}

export async function openFilesFolder(folder: string): Promise<void> {
  await invoke("open_files_folder", { folder });
}

/** Null when no picture was chosen. */
export async function chooseModIcon(): Promise<ModIcon | null> {
  if (!isDesktopRuntime()) return null;
  const path = await open({
    directory: false,
    multiple: false,
    title: t("Elige el icono del mod"),
    filters: [{ name: "PNG, JPG, WebP", extensions: ["png", "jpg", "jpeg", "webp"] }],
  });
  return typeof path === "string" ? invoke<ModIcon>("read_mod_icon", { path }) : null;
}

/** The new folder of the mod goes inside the chosen one. */
export async function chooseModFolderDestination(): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  const selected = await open({ directory: true, multiple: false, title: t("Elige dónde crear la carpeta del mod") });
  return typeof selected === "string" ? selected : null;
}

export async function chooseModDestination(fileName: string): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  return save({
    title: t("Guardar el mod"),
    defaultPath: fileName,
    filters: [{ name: "Moogle Workshop", extensions: ["khmod"] }],
  });
}

export async function reviewModFolder(source: ModFolderSource, operation: ImportOperation): Promise<ModFolderReview> {
  return invokeImport<ModFolderReview>("review_mod_folder", { source }, operation);
}

/** Makes a folder for the files of the option, inside the folder of the mod. */
export async function addModOption(folder: string, name: string): Promise<ModOptionReview> {
  return invoke<ModOptionReview>("add_mod_option", { folder, name });
}

/** Returns the folder where its files are now. Null when it did not have any. */
export async function removeModOption(folder: string, name: string): Promise<string | null> {
  return invoke<string | null>("remove_mod_option", { folder, name });
}

/** The files of the last release of `repository`, which is `author/repository`. They are not downloaded. */
export async function publishedModFiles(repository: string, game: string, operation: ImportOperation): Promise<PublishedFiles> {
  return invokeImport<PublishedFiles>("published_mod_files", { repository, game }, operation);
}

/** Returns the new folder, with the `mod.yml` and the icon of a mod whose files are in a release. */
export async function createReleaseMod(
  game: string, details: ModDetails & { icon: string | null }, files: ReleaseModFile[], destination: string,
): Promise<string> {
  return invoke<string>("create_release_mod", { game, details, files, destination });
}

export async function createMod(
  source: ModFolderSource,
  details: ModDetails & { icon: string | null },
  destination: ModDestination,
  operation: ImportOperation,
): Promise<CreatedMod> {
  return invokeImport<CreatedMod>("create_mod", { source, details, destination }, operation);
}
