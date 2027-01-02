import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { isDesktopRuntime } from "./runtime";

/** Calls `onMod` with the repository of each link that opens the application. */
export function followModLinks(onMod: (repository: string) => void): () => void {
  if (!isDesktopRuntime()) return () => {};
  let stopped = false;
  const ask = () => void invoke<string | null>("linked_mod").then((repository) => {
    if (repository && !stopped) onMod(repository);
  }).catch(() => undefined);
  const listening = listen("mod-link", ask);
  // The link that started the application came before the interface.
  void listening.then(ask);
  return () => {
    stopped = true;
    void listening.then((stop) => stop());
  };
}
