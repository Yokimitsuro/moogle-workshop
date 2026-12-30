import { invoke } from "@tauri-apps/api/core";
import { isDesktopRuntime } from "./runtime";

/** Opens the page of a repository in the browser. */
export async function openRepository(repository: string): Promise<void> {
  if (isDesktopRuntime()) await invoke("open_repository", { repository });
}
