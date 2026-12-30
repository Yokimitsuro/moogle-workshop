export type ModMoveDirection = "earlier" | "later" | "first" | "last";

/** A mod of the profile by its id, or one of the folder of the game by its name there. */
export type MovedMod = { package: string } | { folder: string };

/** Browser-preview equivalent of the core's stable move and priority normalization. */
export function reorderProfileMods<T extends { id: string; priority: number }>(
  mods: readonly T[], modId: string, direction: ModMoveDirection,
): T[] {
  const ordered = [...mods].sort((left, right) =>
    left.priority - right.priority || (left.id < right.id ? -1 : left.id > right.id ? 1 : 0));
  const index = ordered.findIndex((mod) => mod.id === modId);
  if (index < 0) return ordered;
  const target = {
    earlier: Math.max(0, index - 1),
    later: Math.min(ordered.length - 1, index + 1),
    first: 0,
    last: ordered.length - 1,
  }[direction];
  if (index === target) return ordered;
  const [selected] = ordered.splice(index, 1);
  ordered.splice(target, 0, selected);
  return ordered.map((mod, priority) => ({ ...mod, priority }));
}
