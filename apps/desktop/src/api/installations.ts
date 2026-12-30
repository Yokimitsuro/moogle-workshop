import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { invokeImport, type ImportOperation } from "../features/sources/importOperation";
import { t } from "../i18n";
import type { DiscoveryResponse, ManualValidationResponse, ProductSlot } from "../types";
import { isDesktopRuntime } from "./runtime";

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
    {
      id: "kh-mom",
      displayName: "KINGDOM HEARTS Melody of Memory",
      games: ["kh-melody-of-memory"],
      installations: [],
    },
    {
      id: "kh-days-port",
      displayName: "KINGDOM HEARTS 358/2 Days (PC)",
      games: ["kh-358-2-days-port"],
      download: "setup",
      installations: [],
    },
    {
      id: "kh-coded-port",
      displayName: "KINGDOM HEARTS coded (PC)",
      games: ["kh-coded"],
      installations: [],
    },
  ],
};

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
    title: t("Selecciona la carpeta de instalación"),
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

/** Downloads the installer of a game, and opens it. */
export async function installPort(productId: ProductSlot["id"], operation: ImportOperation): Promise<void> {
  await invokeImport<void>("install_port", { productId }, operation);
}

export async function openPortPage(productId: ProductSlot["id"]): Promise<void> {
  await invoke("open_port_page", { productId });
}
