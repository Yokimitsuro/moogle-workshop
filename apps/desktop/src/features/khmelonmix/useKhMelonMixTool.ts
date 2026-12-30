import { useCallback, useEffect, useState } from "react";
import {
  chooseKhMelonMixInstallDirectory,
  chooseKhMelonMixRomDirectory,
  getKhMelonMixProgress,
  getKhMelonMixStatus,
  getKhMelonMixUpdateStatus,
  setKhMelonMixRomDirectory,
} from "../../api/khMelonMix";
import type { KhMelonMixProgress, KhMelonMixStatus, KhMelonMixUpdateStatus } from "../../types";

export type InstallMode = "standalone" | "collection";

function useStatus(root: string | null) {
  const [status, setStatus] = useState<KhMelonMixStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const refresh = useCallback(async () => {
    try {
      setStatus(await getKhMelonMixStatus(root));
      setError(null);
    } catch (reason) {
      setError(String(reason));
    }
  }, [root]);
  useEffect(() => { void refresh(); }, [refresh]);
  return { status, setStatus, error, setError, refresh };
}

/** The state of the tool, and the operations of its panel. */
export function useKhMelonMixTool(
  root: string | null, onStatusChange?: (status: KhMelonMixStatus) => void,
) {
  const { status, setStatus, error, setError, refresh } = useStatus(root);
  const [update, setUpdate] = useState<KhMelonMixUpdateStatus | null>(null);
  const [progress, setProgress] = useState<KhMelonMixProgress | null>(null);
  const [busy, setBusy] = useState(false);
  const [chosenMode, setMode] = useState<InstallMode>("collection");
  const [standaloneRoot, setStandaloneRoot] = useState<string | null>(null);
  const [confirmReplacement, setConfirmReplacement] = useState(false);

  useEffect(() => {
    void getKhMelonMixUpdateStatus().then(setUpdate).catch(() => undefined);
  }, [status?.version]);
  useEffect(() => {
    if (status?.installationMode) setMode(status.installationMode);
  }, [status?.installationMode]);
  useEffect(() => {
    if (status) onStatusChange?.(status);
  }, [onStatusChange, status]);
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
    setProgress({ operationId: id, phase: "checking", completed: 0, total: 0, cancellable: true });
    setError(null);
    try {
      const next = await operation(id);
      setStatus(next);
      await refresh();
    } catch (reason) {
      // The files may have changed before it failed; refreshing clears the error.
      await refresh();
      setError(String(reason));
    } finally {
      setBusy(false);
      setProgress(null);
    }
  }

  async function chooseStandaloneRoot() {
    const directory = await chooseKhMelonMixInstallDirectory();
    if (directory) setStandaloneRoot(directory);
  }

  async function chooseRoms() {
    const directory = await chooseKhMelonMixRomDirectory();
    if (!directory) return;
    try {
      setStatus(await setKhMelonMixRomDirectory(directory));
      setError(null);
    } catch (reason) {
      setError(String(reason));
    }
  }

  const mode = status?.inCollection === false ? "standalone" : chosenMode;
  const installRoot = mode === "collection" ? root : standaloneRoot;
  const needsConfirmation = mode === "collection" && !status?.configured;

  return {
    status, error, update, progress, busy, mode, setMode, standaloneRoot, chooseStandaloneRoot,
    confirmReplacement, setConfirmReplacement, installRoot, needsConfirmation, run, chooseRoms,
  };
}
