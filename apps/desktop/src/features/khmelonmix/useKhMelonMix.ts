import { useCallback, useEffect, useRef, useState } from "react";
import {
  cancelKhMelonMixOperation,
  chooseKhMelonMixInstallDirectory,
  chooseKhMelonMixRomDirectory,
  getKhMelonMixProgress,
  getKhMelonMixStatus,
  getKhMelonMixUpdateStatus,
  openKhMelonMixAssetsDownload,
  setKhMelonMixRomDirectory,
} from "../../api/khMelonMix";
import { errorText } from "../../shared/nativeErrors";
import type { KhMelonMixProgress, KhMelonMixStatus, KhMelonMixUpdateStatus } from "../../types";
import { availableKhMelonMixGames } from "./khMelonMixGames";

export type InstallMode = "standalone" | "collection";

/**
 * The state of the tool, and the operations of its panel. They go on when the player leaves the
 * settings: `onHiddenError` says what went wrong then.
 */
export function useKhMelonMix(root: string | null, isPanelOpen: boolean, onHiddenError: (error: string) => void) {
  const [status, setStatus] = useState<KhMelonMixStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [update, setUpdate] = useState<KhMelonMixUpdateStatus | null>(null);
  const [progress, setProgress] = useState<KhMelonMixProgress | null>(null);
  const [busy, setBusy] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [chosenMode, setMode] = useState<InstallMode>("collection");
  const [standaloneRoot, setStandaloneRoot] = useState<string | null>(null);
  const [confirmReplacement, setConfirmReplacement] = useState(false);
  const isSeen = useRef(isPanelOpen);

  const fail = useCallback((reason: unknown) => {
    setError(errorText(reason));
    if (!isSeen.current) onHiddenError(errorText(reason));
  }, [onHiddenError]);

  const refresh = useCallback(async () => {
    try {
      setStatus(await getKhMelonMixStatus(root));
      setError(null);
    } catch (reason) {
      fail(reason);
    }
  }, [root, fail]);

  // The player can have changed the folders since the panel was closed.
  useEffect(() => {
    isSeen.current = isPanelOpen;
    void refresh();
  }, [refresh, isPanelOpen]);
  useEffect(() => {
    if (isPanelOpen) void getKhMelonMixUpdateStatus().then(setUpdate).catch(() => undefined);
  }, [isPanelOpen, status?.version]);
  useEffect(() => {
    if (status?.installationMode) setMode(status.installationMode);
  }, [status?.installationMode]);
  useEffect(() => {
    if (!busy) return;
    const timer = window.setInterval(() => {
      void getKhMelonMixProgress().then(setProgress).catch(() => undefined);
    }, 250);
    return () => window.clearInterval(timer);
  }, [busy]);

  async function run(operation: (id: string) => Promise<KhMelonMixStatus>) {
    const id = crypto.randomUUID();
    setBusy(true);
    setCancelling(false);
    setProgress({ operationId: id, phase: "checking", completed: 0, total: 0, cancellable: true });
    setError(null);
    try {
      setStatus(await operation(id));
      await refresh();
    } catch (reason) {
      // The files may have changed before it failed; refreshing clears the error.
      await refresh();
      fail(reason);
    } finally {
      setBusy(false);
      setProgress(null);
    }
  }

  async function cancel() {
    if (!progress || cancelling) return;
    setCancelling(true);
    // It can be too late to stop. Then it only goes on.
    try { await cancelKhMelonMixOperation(progress.operationId); }
    catch { setCancelling(false); }
  }

  async function chooseStandaloneRoot() {
    try {
      const directory = await chooseKhMelonMixInstallDirectory();
      if (directory) setStandaloneRoot(directory);
    } catch (reason) {
      fail(reason);
    }
  }

  async function chooseRoms() {
    try {
      const directory = await chooseKhMelonMixRomDirectory();
      if (!directory) return;
      setStatus(await setKhMelonMixRomDirectory(directory));
      setError(null);
    } catch (reason) {
      fail(reason);
    }
  }

  const mode = status?.inCollection === false ? "standalone" : chosenMode;
  return {
    root, status, games: availableKhMelonMixGames(status),
    error, update, progress, busy, cancelling, mode, setMode, standaloneRoot, chooseStandaloneRoot,
    confirmReplacement, setConfirmReplacement,
    installRoot: mode === "collection" ? root : standaloneRoot,
    needsConfirmation: mode === "collection" && !status?.configured,
    run, cancel, chooseRoms,
    openAssets: () => void openKhMelonMixAssetsDownload().catch(fail),
  };
}

export type KhMelonMix = ReturnType<typeof useKhMelonMix>;
