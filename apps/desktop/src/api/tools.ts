import { invoke } from "@tauri-apps/api/core";
import { invokeImport, type ImportOperation } from "../features/sources/importOperation";
import type { InstalledTool, ToolCatalog, ToolDetails } from "../types";
import { isDesktopRuntime } from "./runtime";

export async function getToolCatalog(refresh: boolean): Promise<ToolCatalog> {
  if (!isDesktopRuntime()) return { tools: [], complete: true };
  return invoke<ToolCatalog>("tool_catalog", { refresh });
}

export async function getToolDetails(repository: string): Promise<ToolDetails> {
  return invoke<ToolDetails>("tool_details", { repository });
}

export async function getInstalledTools(): Promise<InstalledTool[]> {
  return isDesktopRuntime() ? invoke<InstalledTool[]>("installed_tools") : [];
}

/** The repositories of the installed tools that have a newer version. */
export async function getOutdatedTools(): Promise<string[]> {
  return isDesktopRuntime() ? invoke<string[]>("outdated_tools") : [];
}

export async function installTool(repository: string, operation: ImportOperation): Promise<InstalledTool[]> {
  return invokeImport<InstalledTool[]>("install_tool", { repository }, operation);
}

export async function removeTool(repository: string): Promise<InstalledTool[]> {
  return invoke<InstalledTool[]>("remove_tool", { repository });
}

export async function openTool(repository: string): Promise<void> {
  await invoke("open_tool", { repository });
}

export async function openToolFolder(repository: string): Promise<void> {
  await invoke("open_tool_folder", { repository });
}
