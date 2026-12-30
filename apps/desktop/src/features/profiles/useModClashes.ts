import { useEffect, useState } from "react";
import { loadModClashes } from "../../api/profiles";
import type { ModClash, ModSummary, ProfileSummary } from "../../types";
import { profilePreviewKey } from "./preview/profilePreviewKey";

/** The mods of a profile that change the same files. It never delays a change of the profile. */
export function useModClashes(profile: ProfileSummary, packages: ModSummary[], busy: boolean): ModClash[] {
  const [clashes, setClashes] = useState<ModClash[]>([]);
  const key = profilePreviewKey(profile, packages);
  const hasSeveral = profile.mods.filter((mod) => mod.enabled).length > 1;
  useEffect(() => {
    if (busy) return;
    if (!hasSeveral) {
      setClashes([]);
      return;
    }
    let cancelled = false;
    // Several quick changes are checked only once.
    const timer = window.setTimeout(() => {
      loadModClashes(profile.id)
        .then((found) => { if (!cancelled) setClashes(found); })
        // The game explains what is wrong with a mod when the player presses Play.
        .catch(() => { if (!cancelled) setClashes([]); });
    }, 160);
    return () => { cancelled = true; window.clearTimeout(timer); };
  }, [busy, hasSeveral, key, profile.id]);
  return clashes;
}
