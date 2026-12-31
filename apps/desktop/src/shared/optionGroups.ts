export interface GroupedOption {
  id: string;
  name: string;
  /** Only one of the options with the same group can be on. */
  group?: string | null;
}

/** Puts together the options of each group. The free ones are alone. */
export function groupOptions<Option extends GroupedOption>(options: Option[]): { group: string | null; options: Option[] }[] {
  const groups: { group: string | null; options: Option[] }[] = [];
  for (const option of options) {
    const group = option.group ?? null;
    const found = group === null ? undefined : groups.find((other) => other.group === group);
    if (found) found.options.push(option);
    else groups.push({ group, options: [option] });
  }
  return groups;
}

/** The options that are on after changing one. The others of its group are turned off. */
export function changeOption(options: GroupedOption[], chosen: string[], id: string, on: boolean): string[] {
  if (!on) return chosen.filter((other) => other !== id);
  const group = options.find((option) => option.id === id)?.group;
  const excluded = options.filter((option) => group && option.group === group).map((option) => option.id);
  return [...chosen.filter((other) => other !== id && !excluded.includes(other)), id];
}

/** Some names repeat the one of the group, as in "Crown: Silver". */
export function nameInGroup({ name, group }: GroupedOption): string {
  const start = group + ": ";
  return group && name.startsWith(start) ? name.slice(start.length) : name;
}
