import { useEffect, useRef, useState } from "react";
import {
  getInstalledTools, getOutdatedTools, installTool, openTool, openToolFolder, removeTool,
} from "../../api/tools";
import { t } from "../../i18n";
import type { InstalledTool } from "../../types";
import { isImportCancelled, type ImportOperationRunner } from "../sources/importOperation";
import { isSameRepository } from "./toolList";

const CHECK_AGAIN_AFTER = 10 * 60 * 1000;

/** The installed tools. New versions are looked for at the start, and later when their page opens. */
export function useTools({ run, busy, toolsOpen, setError }: {
  run: ImportOperationRunner;
  /** Only one thing can be downloaded at a time. */
  busy: boolean;
  toolsOpen: boolean;
  setError: (error: string | null) => void;
}) {
  const [installed, setInstalled] = useState<InstalledTool[]>([]);
  const [outdated, setOutdated] = useState<string[]>([]);
  const [working, setWorking] = useState<string | null>(null);
  const lastCheck = useRef<number | null>(null);

  const report = (reason: unknown) => {
    if (!isImportCancelled(reason)) setError(reason instanceof Error ? reason.message : String(reason));
  };

  const load = () => void getInstalledTools().then(setInstalled).catch(report);
  // Without internet the tools work the same.
  const lookForVersions = () => void getOutdatedTools().then(setOutdated).catch(() => undefined);

  useEffect(load, []);

  useEffect(() => {
    const now = Date.now();
    if (lastCheck.current !== null && (!toolsOpen || now - lastCheck.current < CHECK_AGAIN_AFTER)) return;
    lastCheck.current = now;
    lookForVersions();
  }, [toolsOpen]);

  async function change(repository: string, action: () => Promise<InstalledTool[]>) {
    setError(null);
    setWorking(repository);
    try {
      setInstalled(await action());
      setOutdated((current) => current.filter((other) => !isSameRepository(other, repository)));
    } catch (reason) {
      report(reason);
    } finally {
      setWorking(null);
    }
  }

  return {
    installed,
    outdated,
    /** The one that is changing. */
    working,
    busy: busy || working !== null,
    /** Also brings the last version of one that is installed. */
    install: (repository: string) => change(repository, () =>
      run((operation) => installTool(repository, operation), t("Descarga cancelada."))),
    remove: (repository: string) => change(repository, () => removeTool(repository)),
    open: (repository: string) => { openTool(repository).catch(report); },
    openFolder: (repository: string) => { openToolFolder(repository).catch(report); },
    /** The new folder can already have some. */
    reload: () => { load(); lookForVersions(); },
    report,
  };
}

export type Tools = ReturnType<typeof useTools>;
