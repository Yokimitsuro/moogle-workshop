import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** How much is done of something slow, such as a download. */
export interface ImportProgress {
  operationId: string;
  stage: string;
  completed: number;
  total: number | null;
  cancellable: boolean;
}
export interface ImportOperation {
  operationId: string;
  onProgress: (progress: ImportProgress) => void;
}

export async function invokeImport<T>(
  command: string, args: Record<string, unknown>, operation: ImportOperation,
): Promise<T> {
  // Register before invoking, so even a short native job cannot outrun its listener.
  const unlisten = await listen<ImportProgress>("mod-operation-progress", ({ payload }) => {
    if (payload.operationId === operation.operationId) operation.onProgress(payload);
  });
  try {
    return await invoke<T>(command, { ...args, operationId: operation.operationId });
  } finally { unlisten(); }
}

/** False when it is too late to cancel. */
export function cancelImport(operationId: string): Promise<boolean> {
  return invoke<boolean>("cancel_mod_operation", { operationId });
}
