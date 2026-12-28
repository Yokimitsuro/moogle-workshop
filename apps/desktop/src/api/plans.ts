import { invoke } from "@tauri-apps/api/core";
import type { PatchPlanPreview } from "../types";
import { isDesktopRuntime } from "./runtime";

export async function previewProfilePlan(
  profileId: string,
): Promise<PatchPlanPreview> {
  if (!isDesktopRuntime()) {
    throw new Error(
      "La verificación del PatchPlan requiere ejecutar la aplicación de escritorio",
    );
  }
  return invoke<PatchPlanPreview>("preview_profile_plan", { profileId });
}

export async function readPreviewPage(previewId: string, operationPage: number, conflictPage: number): Promise<PatchPlanPreview> {
  return invoke<PatchPlanPreview>("preview_plan_page", { previewId, operationPage, conflictPage });
}
