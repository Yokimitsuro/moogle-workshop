import type { ModClash, ProfileModSummary } from "../../types";

export interface ClashNote {
  /** The name of the mod that wins. */
  winner: string;
  files: number;
  total: number;
}

/** What a mod of the profile loses, starting with the mod that takes the most from it. */
export function clashNotes(modId: string, clashes: ModClash[], mods: ProfileModSummary[]): ClashNote[] {
  const enabled = new Map(mods.filter((mod) => mod.enabled).map((mod) => [mod.id, mod.name]));
  if (!enabled.has(modId)) return [];
  return clashes
    .filter((clash) => clash.modId === modId && enabled.has(clash.winnerId))
    .sort((a, b) => b.files - a.files)
    .map(({ winnerId, files, total }) => ({ winner: enabled.get(winnerId) ?? winnerId, files, total }));
}
