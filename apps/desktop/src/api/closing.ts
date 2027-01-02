import { listen } from "@tauri-apps/api/event";
import { message } from "@tauri-apps/plugin-dialog";
import { t } from "../i18n";
import { isDesktopRuntime } from "./runtime";

/** The window does not close while the files of a game are changing. Without this, it seems broken. */
export function sayWhyItStaysOpen(): void {
  if (!isDesktopRuntime()) return;
  const explain = () => message(t("Espera a que termine lo que está en marcha. Si se cortara ahora, quedaría a medias."), {
    title: t("Todavía no se puede cerrar"), kind: "info",
  });
  void listen("stays-open", () => void explain().catch(() => undefined)).catch(() => undefined);
}
