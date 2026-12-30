import { useSyncExternalStore } from "react";

type Kind = "mods" | "tools";
type Favorites = Record<Kind, string[]>;

const storageKey = "moogle-workshop.favorites.v1";

export function readFavorites(raw: string | null): Favorites {
  const keys = (list: unknown) => Array.isArray(list)
    ? [...new Set(list.filter((key): key is string => typeof key === "string"))] : [];
  try {
    const { mods, tools } = JSON.parse(raw ?? "{}") as Partial<Record<Kind, unknown>>;
    return { mods: keys(mods), tools: keys(tools) };
  } catch { return { mods: [], tools: [] }; }
}

function load(): Favorites {
  try { return readFavorites(globalThis.localStorage?.getItem(storageKey) ?? null); }
  catch { return readFavorites(null); }
}

let current = load();
const listeners = new Set<() => void>();

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

export function toggleFavorite(kind: Kind, key: string) {
  const marked = current[kind];
  current = { ...current, [kind]: marked.includes(key) ? marked.filter((other) => other !== key) : [...marked, key] };
  try { globalThis.localStorage?.setItem(storageKey, JSON.stringify(current)); }
  catch { /* They still apply for this session. */ }
  for (const listener of listeners) listener();
}

/** What the player marked with a heart. */
export function useFavorites(kind: Kind) {
  const marked = useSyncExternalStore(subscribe, () => current, () => current)[kind];
  return {
    isFavorite: (key: string) => marked.includes(key),
    toggle: (key: string) => toggleFavorite(kind, key),
  };
}

/** Both groups keep their order. */
export function putFirst<Item>(items: Item[], isFirst: (item: Item) => boolean): Item[] {
  return [...items.filter(isFirst), ...items.filter((item) => !isFirst(item))];
}
