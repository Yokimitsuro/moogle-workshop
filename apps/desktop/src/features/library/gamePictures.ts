import { useSyncExternalStore } from "react";
import { gameLabels } from "../../shared/gameLabels";
import { isPicture } from "../themes/customTheme";

/** The pictures of the player, by game. The other games have the one of the application. */
type GamePictures = Readonly<Record<string, string>>;

const keyOf = (gameId: string) => `moogle-workshop.game-picture.${gameId}`;

export function readGamePictures(read: (key: string) => string | null): GamePictures {
  const pictures = Object.keys(gameLabels).map((gameId) => [gameId, read(keyOf(gameId))] as const);
  return Object.fromEntries(pictures.filter((entry): entry is [string, string] => isPicture(entry[1])));
}

function load(): GamePictures {
  try { return readGamePictures((key) => globalThis.localStorage?.getItem(key) ?? null); }
  catch { return {}; }
}

let current = load();
const listeners = new Set<() => void>();

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

/** Null brings back the original one. Returns false if the picture does not fit. */
export function setGamePicture(gameId: string, picture: string | null): boolean {
  try {
    if (picture) globalThis.localStorage?.setItem(keyOf(gameId), picture);
    else globalThis.localStorage?.removeItem(keyOf(gameId));
  } catch { return false; }
  const { [gameId]: _, ...others } = current;
  current = picture ? { ...others, [gameId]: picture } : others;
  for (const listener of listeners) listener();
  return true;
}

export function useGamePicture(gameId: string): string | null {
  return useSyncExternalStore(subscribe, () => current, () => current)[gameId] ?? null;
}
