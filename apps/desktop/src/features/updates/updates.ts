import { invoke } from "@tauri-apps/api/core";
import { t } from "../../i18n";
import { relaunch } from "@tauri-apps/plugin-process";
import {
  check,
  type DownloadEvent,
  type Update,
} from "@tauri-apps/plugin-updater";

export interface ClientUpdateInfo {
  currentVersion: string;
  version: string;
  notes: string | null;
  date: string | null;
}

export interface DownloadProgress {
  downloaded: number;
  total: number | null;
  finished: boolean;
}

const emptyProgress: DownloadProgress = {
  downloaded: 0,
  total: null,
  finished: false,
};

let pendingUpdate: Update | null = null;
let downloaded = false;

function isDesktopRuntime(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

export async function checkForClientUpdate(): Promise<ClientUpdateInfo | null> {
  if (!isDesktopRuntime()) return null;
  if (pendingUpdate) {
    await pendingUpdate.close();
    pendingUpdate = null;
  }
  const update = await check({ timeout: 15_000 });
  if (!update) return null;
  pendingUpdate = update;
  downloaded = false;
  return {
    currentVersion: update.currentVersion,
    version: update.version,
    notes: update.body?.slice(0, 500) ?? null,
    date: update.date ?? null,
  };
}

export async function installClientUpdate(
  onProgress: (progress: DownloadProgress) => void,
): Promise<void> {
  const update = pendingUpdate;
  if (!update) throw new Error(t("No hay una actualización pendiente"));
  // Installing closes the application, and a game can be started during the download.
  const waitForGames = () => invoke("ready_to_update");
  await waitForGames();
  if (!downloaded) {
    let progress = emptyProgress;
    onProgress(progress);
    await update.download((event) => {
      progress = nextDownloadProgress(progress, event);
      onProgress(progress);
    });
    downloaded = true;
  }
  await waitForGames();
  await update.install();
  pendingUpdate = null;
  await relaunch();
}

export function nextDownloadProgress(
  current: DownloadProgress,
  event: DownloadEvent,
): DownloadProgress {
  if (event.event === "Started") {
    return {
      downloaded: 0,
      total: event.data.contentLength ?? null,
      finished: false,
    };
  }
  if (event.event === "Progress") {
    const downloaded = current.downloaded + event.data.chunkLength;
    return {
      ...current,
      downloaded:
        current.total === null ? downloaded : Math.min(downloaded, current.total),
    };
  }
  return {
    ...current,
    downloaded: current.total ?? current.downloaded,
    finished: true,
  };
}

export function downloadPercent(progress: DownloadProgress): number | null {
  if (progress.total === null || progress.total === 0) return null;
  return Math.round((progress.downloaded / progress.total) * 100);
}
