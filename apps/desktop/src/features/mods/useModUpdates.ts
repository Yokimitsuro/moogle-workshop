import { useEffect, useRef, useState } from "react";
import { checkModVersions, updateMod } from "../../api/mods";
import { t } from "../../i18n";
import { errorText } from "../../shared/nativeErrors";
import type { ModSummary, OutdatedMod } from "../../types";
import type { ModProfiles } from "../profiles/useModProfiles";
import type { ImportOperationRunner } from "../sources/importOperation";
import { checkResult, isSameVersion, updateEach } from "./modVersions";

const CHECK_AGAIN_AFTER = 10 * 60 * 1000;

/** Looks for new versions of the mods when the application starts, and later in Mis mods, by itself or with a button. */
export function useModUpdates({ profiles, run, busy, modsOpen, setError }: {
  profiles: ModProfiles;
  run: ImportOperationRunner;
  /** Only one mod can be downloaded at a time. */
  busy: boolean;
  modsOpen: boolean;
  setError: (error: string | null) => void;
}) {
  const [found, setFound] = useState<OutdatedMod[]>([]);
  const [updating, setUpdating] = useState<ModSummary | null>(null);
  const [checking, setChecking] = useState(false);
  /** What the button found, in words. */
  const [notice, setNotice] = useState<string | null>(null);
  const lastCheck = useRef<number | null>(null);
  const { loaded } = profiles;

  useEffect(() => {
    const now = Date.now();
    const isRecent = lastCheck.current !== null && (!modsOpen || now - lastCheck.current < CHECK_AGAIN_AFTER);
    if (!loaded || isRecent) return;
    lastCheck.current = now;
    // Without internet there is nothing to show, and the mods work the same.
    void checkModVersions().then((versions) => setFound(versions.outdated)).catch(() => undefined);
  }, [loaded, modsOpen]);

  useEffect(() => { setNotice(null); }, [modsOpen]);

  const outdated = profiles.mods.filter((mod) => found.some((item) => isSameVersion(item, mod)));

  async function check() {
    setChecking(true);
    setNotice(null);
    setError(null);
    lastCheck.current = Date.now();
    try {
      const versions = await checkModVersions();
      setFound(versions.outdated);
      setNotice(checkResult(versions));
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setChecking(false);
    }
  }

  async function update(mods: ModSummary[]) {
    setError(null);
    setNotice(null);
    const failures = await updateEach(mods, async (mod) => {
      setUpdating(mod);
      const library = await run((operation) => updateMod(mod, operation),
        t("Actualización cancelada."));
      profiles.showLibrary(library);
      return library;
    });
    setUpdating(null);
    if (failures.length) setError(failures.join(" "));
  }

  return { outdated, updating, checking, notice, busy: busy || updating !== null, check, update };
}

export type ModUpdates = ReturnType<typeof useModUpdates>;
