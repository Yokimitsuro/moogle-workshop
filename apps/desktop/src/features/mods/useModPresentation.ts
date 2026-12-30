import { useEffect, useState } from "react";
import { getModPresentation } from "../../api/mods";
import { artworkThumbnail } from "../../shared/artworkThumbnail";
import type { ModPresentation, ModSummary } from "../../types";

const empty: ModPresentation = { description: null, repositoryUrl: null, icon: null, previews: [] };
const basicCache = new Map<string, Promise<ModPresentation>>();
const previewCache = new Map<string, Promise<ModPresentation>>();
let requests = 0;
const waiting: (() => void)[] = [];

async function fetchPresentation(mod: ModSummary, previews: boolean): Promise<ModPresentation> {
  if (requests >= 2) await new Promise<void>((resolve) => waiting.push(resolve));
  else requests++;
  try {
    const presentation = await getModPresentation(mod, previews);
    if (!presentation) return empty;
    return { ...presentation, icon: await artworkThumbnail(presentation.icon) };
  } finally {
    const next = waiting.shift();
    if (next) next(); else requests--;
  }
}

function cachedPresentation(mod: ModSummary, previews: boolean) {
  const cache = previews ? previewCache : basicCache;
  const key = JSON.stringify([mod.id, mod.version, mod.path]);
  let request = cache.get(key);
  if (!request) {
    request = fetchPresentation(mod, previews).catch((error: unknown) => { cache.delete(key); throw error; });
    cache.set(key, request);
    const capacity = previews ? 4 : 32;
    while (cache.size > capacity) cache.delete(cache.keys().next().value!);
  }
  return request;
}

export function useModPresentation(mod: ModSummary | undefined, previews = false, enabled = true) {
  const [result, setResult] = useState<{ key: string; data: ModPresentation; failed: boolean } | null>(null);
  const key = mod ? JSON.stringify([mod.id, mod.version, mod.path, previews]) : "";
  useEffect(() => {
    if (!mod || !enabled) return;
    let cancelled = false;
    void cachedPresentation(mod, previews).then(
      (data) => { if (!cancelled) setResult({ key, data, failed: false }); },
      () => { if (!cancelled) setResult({ key, data: empty, failed: true }); },
    );
    return () => { cancelled = true; };
  }, [mod, key, previews, enabled]);
  return {
    data: result?.key === key ? result.data : empty,
    loading: !!mod && enabled && result?.key !== key,
    failed: result?.key === key && result.failed,
  };
}
