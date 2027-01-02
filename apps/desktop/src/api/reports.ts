import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { t } from "../i18n";
import type { Report } from "../types";
import { isDesktopRuntime } from "./runtime";

/** Returns the page of the new issue in GitHub. `file` is where the file of the player is. */
export function sendReport(report: Report, file: string | null): Promise<string> {
  return invoke<string>("send_report", { report, file });
}

/** A file to send, such as a save. Null when nothing was chosen. Fails when it is too large. */
export async function chooseReportFile(): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  const path = await open({ multiple: false, title: t("Elige tu partida u otro archivo") });
  if (typeof path !== "string") return null;
  await invoke("check_report_file", { path });
  return path;
}
