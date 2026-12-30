import { useEffect, useState } from "react";
import { useVisibleMod } from "../mods/useVisibleMod";

const MAX_AT_ONCE = 6;

/** Cards are completed while the player scrolls, a few at a time. */
export function repositoryDetails<Details>(fetchDetails: (repository: string) => Promise<Details>, missing: Details) {
  const known = new Map<string, Promise<Details>>();
  const waiting: (() => void)[] = [];
  let loading = 0;

  async function inTurn(repository: string): Promise<Details> {
    if (loading >= MAX_AT_ONCE) await new Promise<void>((resolve) => waiting.push(resolve));
    else loading++;
    try {
      return await fetchDetails(repository);
    } finally {
      const next = waiting.shift();
      if (next) next(); else loading--;
    }
  }

  function detailsOf(repository: string): Promise<Details> {
    let details = known.get(repository);
    if (!details) {
      details = inTurn(repository).catch(() => {
        // Offline or refused: a later visit tries again.
        known.delete(repository);
        return missing;
      });
      known.set(repository, details);
    }
    return details;
  }

  function useDetails(repository: string) {
    const { ref, visible } = useVisibleMod();
    const [details, setDetails] = useState<Details | null>(null);
    useEffect(() => {
      if (!visible) return;
      let cancelled = false;
      void detailsOf(repository).then((found) => { if (!cancelled) setDetails(found); });
      return () => { cancelled = true; };
    }, [repository, visible]);
    return { artwork: ref, details };
  }

  return { detailsOf, useDetails };
}
