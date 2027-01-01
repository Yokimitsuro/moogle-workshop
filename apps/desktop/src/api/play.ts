import { invoke } from "@tauri-apps/api/core";

/** What Moogle Workshop has changed in the folder of a game. */
export interface InstallStatus {
  transactions: { id: string; state: string; files: string[] }[];
}

export interface InstallProgress {
  operationId: string;
  phase: string;
  completed: number;
  total: number;
  entry: number;
  entries: number;
  cancellable: boolean;
}

export interface CodeReview {
  status: "luaConsent";
  key: string;
  version: string;
  panaceaVersion: string | null;
  installPanacea: boolean;
  mods: { name: string; changed: boolean; files: string[] }[];
  loaderChanged: boolean;
  replacementFiles: string[];
  existingRuntime: boolean;
}

/** The game has started, or the player has to do something first: accept the code of the mods, or
 * turn off the cloud of Steam. */
export type PlayResult = { status: "ready" } | { status: "steamCloud" } | CodeReview;

export function launchGame(request: {
  root: string;
  productId: string;
  gameId: string;
  /** Without a profile, the game is played as it came. */
  profileId: string | null;
  operationId: string;
  /** The review that the player has just accepted. */
  luaConsentKey: string | null;
}): Promise<PlayResult> {
  return invoke<PlayResult>("run_profile_launch", request);
}

/** Null when no game is being prepared or restored. */
export function getInstallProgress(): Promise<InstallProgress | null> {
  return invoke<InstallProgress | null>("profile_install_progress");
}

export async function cancelLaunch(operationId: string): Promise<void> {
  await invoke("cancel_profile_install", { operationId });
}

export function getInstallStatus(root: string): Promise<InstallStatus> {
  return invoke<InstallStatus>("profile_install_status", { root });
}

/** Leaves the files of the game as they were before using mods. */
export function restoreGame(root: string, confirmed: boolean, operationId: string): Promise<InstallStatus> {
  return invoke<InstallStatus>("restore_game", { root, confirmed, operationId });
}

/** The mods that can run code without asking again. */
export interface ApprovedMods {
  mods: string[];
  loaderOnly: boolean;
}

export function getApprovedMods(): Promise<ApprovedMods> {
  return invoke<ApprovedMods>("approved_mods");
}

export async function forgetApprovedCode(): Promise<void> {
  await invoke("forget_approved_code");
}
