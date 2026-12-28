import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { artworkThumbnail } from "../../shared/artworkThumbnail";
import type { ModSummary } from "../../types";

interface Presentation { description: string | null; repositoryUrl: string | null; icon: string | null; previews: string[] }
const empty: Presentation = { description: null, repositoryUrl: null, icon: null, previews: [] };
const basicCache = new Map<string, Promise<Presentation>>();
const previewCache = new Map<string, Promise<Presentation>>();
let requests = 0;
const waiting: (() => void)[] = [];

async function fetchPresentation(mod: ModSummary, previews: boolean): Promise<Presentation> {
  if (!("__TAURI_INTERNALS__" in window)) return empty;
  if (requests >= 2) await new Promise<void>((resolve) => waiting.push(resolve));
  else requests++;
  try {
    const presentation = await invoke<Presentation>("get_mod_presentation", {
      modId: mod.id, version: mod.version, includePreviews: previews,
    });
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
  const [result, setResult] = useState<{ key: string; data: Presentation; failed: boolean } | null>(null);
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
