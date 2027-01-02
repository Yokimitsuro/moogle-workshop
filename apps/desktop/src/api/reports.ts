import { invoke } from "@tauri-apps/api/core";
import type { Report } from "../types";

/** Returns the page of the new issue in GitHub. */
export function sendReport(report: Report): Promise<string> {
  return invoke<string>("send_report", { report });
}
