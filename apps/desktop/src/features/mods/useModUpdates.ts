import { useEffect, useRef, useState } from "react";
import { loadOutdatedMods, updateMod } from "../../api/mods";
import { t } from "../../i18n";
import type { ModSummary, OutdatedMod } from "../../types";
import type { ModProfiles } from "../profiles/useModProfiles";
import type { ImportOperationRunner } from "../sources/importOperation";
import { isSameVersion, updateEach } from "./modVersions";

const CHECK_AGAIN_AFTER = 10 * 60 * 1000;

/** Looks for new versions of the mods when the application starts, and later when the player opens Mis mods. */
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
  const lastCheck = useRef<number | null>(null);
  const { loaded } = profiles;

  useEffect(() => {
    const now = Date.now();
    const isRecent = lastCheck.current !== null && (!modsOpen || now - lastCheck.current < CHECK_AGAIN_AFTER);
    if (!loaded || isRecent) return;
    lastCheck.current = now;
    // Without internet there is nothing to show, and the mods work the same.
    void loadOutdatedMods().then(setFound).catch(() => undefined);
  }, [loaded, modsOpen]);

  const outdated = profiles.mods.filter((mod) => found.some((item) => isSameVersion(item, mod)));

  async function update(mods: ModSummary[]) {
    setError(null);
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

  return { outdated, updating, busy: busy || updating !== null, update };
}

export type ModUpdates = ReturnType<typeof useModUpdates>;
