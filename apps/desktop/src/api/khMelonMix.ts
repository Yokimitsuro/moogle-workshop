import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { t } from "../i18n";
import type { KhMelonMixProgress, KhMelonMixStatus, KhMelonMixUpdateStatus } from "../types";
import { isDesktopRuntime } from "./runtime";

export async function chooseKhMelonMixRomDirectory(): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  const selected = await open({
    directory: true,
    multiple: false,
    title: t("Selecciona la carpeta que contiene days.nds o recoded.nds"),
  });
  return typeof selected === "string" ? selected : null;
}

export async function chooseKhMelonMixInstallDirectory(): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  const selected = await open({
    directory: true,
    multiple: false,
    title: t("Selecciona una carpeta vacía para KHMelonMix"),
  });
  return typeof selected === "string" ? selected : null;
}

export async function getKhMelonMixStatus(root: string | null): Promise<KhMelonMixStatus> {
  if (!isDesktopRuntime()) {
    return {
      supported: true,
      inCollection: true,
      configured: false,
      installationMode: null,
      version: "0.9.3",
      installationRoot: root ?? "",
      executablePath: root ? `${root}\\Image\\melon\\MelonMix.exe` : "",
      installed: false,
      managed: false,
      needsReplacementConfirmation: false,
      romDirectory: null,
      daysAvailable: false,
      recodedAvailable: false,
      assetsInstalled: false,
      issue: null,
    };
  }
  return invoke<KhMelonMixStatus>("khmelonmix_status", { root });
}

export async function setKhMelonMixRomDirectory(
  directory: string,
): Promise<KhMelonMixStatus> {
  return invoke<KhMelonMixStatus>("set_khmelonmix_rom_directory", { directory });
}

export async function getKhMelonMixUpdateStatus(): Promise<KhMelonMixUpdateStatus> {
  return invoke<KhMelonMixUpdateStatus>("khmelonmix_update_status");
}

export async function openKhMelonMixAssetsDownload(): Promise<void> {
  return invoke("open_khmelonmix_assets_download");
}

export async function getKhMelonMixProgress(): Promise<KhMelonMixProgress | null> {
  return invoke<KhMelonMixProgress | null>("khmelonmix_progress");
}

export async function installKhMelonMix(
  root: string,
  mode: "standalone" | "collection",
  confirmedReplacement: boolean,
  operationId: string,
): Promise<KhMelonMixStatus> {
  return invoke<KhMelonMixStatus>("install_khmelonmix", {
    root,
    mode,
    confirmedReplacement,
    operationId,
  });
}

export async function removeKhMelonMix(
  operationId: string,
): Promise<KhMelonMixStatus> {
  return invoke<KhMelonMixStatus>("remove_khmelonmix", { operationId });
}

export async function installKhMelonMixAssets(
  operationId: string,
): Promise<KhMelonMixStatus> {
  return invoke<KhMelonMixStatus>("install_khmelonmix_assets", { operationId });
}

export async function cancelKhMelonMixOperation(operationId: string): Promise<void> {
  return invoke("cancel_khmelonmix_operation", { operationId });
}

/** A profile with mods plays a copy of the ROM, which is made here when it is needed. */
export async function launchKhMelonMix(game: "days" | "recoded", profileId: string | null): Promise<void> {
  return invoke("launch_khmelonmix", { game, profileId });
}
