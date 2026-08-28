import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  DiscoveryResponse,
  ManualValidationResponse,
  ModSummary,
  ProductSlot,
} from "./types";

const browserPreview: DiscoveryResponse = {
  detectedCount: 0,
  warnings: [],
  products: [
    {
      id: "kh-1.5-2.5",
      displayName: "KINGDOM HEARTS -HD 1.5+2.5 ReMIX-",
      games: [
        "kh1-final-mix",
        "kh-re-chain-of-memories",
        "kh2-final-mix",
        "kh-birth-by-sleep-final-mix",
      ],
      installations: [],
    },
    {
      id: "kh-2.8",
      displayName: "KINGDOM HEARTS HD 2.8 Final Chapter Prologue",
      games: ["kh-dream-drop-distance-hd", "kh-0.2-birth-by-sleep"],
      installations: [],
    },
    {
      id: "kh3",
      displayName: "KINGDOM HEARTS III + Re Mind",
      games: ["kh3-remind"],
      installations: [],
    },
  ],
};

function isDesktopRuntime(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

export async function discoverInstallations(): Promise<DiscoveryResponse> {
  if (!isDesktopRuntime()) {
    return browserPreview;
  }
  return invoke<DiscoveryResponse>("discover_installations");
}

export async function chooseInstallationRoot(): Promise<string | null> {
  if (!isDesktopRuntime()) {
    return null;
  }
  const selected = await open({
    directory: true,
    multiple: false,
    title: "Selecciona la carpeta de instalación",
  });
  return typeof selected === "string" ? selected : null;
}

export async function validateManualInstallation(
  productId: ProductSlot["id"],
  root: string,
): Promise<ManualValidationResponse> {
  return invoke<ManualValidationResponse>("validate_manual_installation", {
    productId,
    root,
  });
}

export async function chooseModPackage(): Promise<string | null> {
  if (!isDesktopRuntime()) {
    return null;
  }
  const selected = await open({
    directory: false,
    multiple: false,
    title: "Importa un paquete KH Mod",
    filters: [{ name: "KH Mod package", extensions: ["khmod"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function inspectModPackage(path: string): Promise<ModSummary> {
  return invoke<ModSummary>("inspect_mod_package", { path });
}

export async function loadModLibrary(): Promise<ModSummary[]> {
  if (!isDesktopRuntime()) {
    return [];
  }
  return invoke<ModSummary[]>("load_mod_library");
}

export async function importModPackage(path: string): Promise<ModSummary> {
  return invoke<ModSummary>("import_mod_package", { path });
}

export async function removeModPackage(
  modId: string,
  version: string,
): Promise<ModSummary[]> {
  return invoke<ModSummary[]>("remove_mod_package", { modId, version });
}
