import { useEffect, useState } from "react";
import { getKhMelonMixStatus } from "../../api/khMelonMix";
import { errorText } from "../../shared/nativeErrors";
import type { KhMelonMixStatus } from "../../types";
import { availableKhMelonMixGames } from "./khMelonMixGames";

export function useKhMelonMix(root: string | null, setError: (error: string) => void) {
  const [status, setStatus] = useState<KhMelonMixStatus | null>(null);

  useEffect(() => {
    let cancelled = false;
    void getKhMelonMixStatus(root).then((next) => {
      if (!cancelled) setStatus(next);
    }).catch((reason: unknown) => {
      if (!cancelled) setError(errorText(reason));
    });
    return () => { cancelled = true; };
  }, [root, setError]);

  return { root, status, setStatus, games: availableKhMelonMixGames(status) };
}

export type KhMelonMix = ReturnType<typeof useKhMelonMix>;
