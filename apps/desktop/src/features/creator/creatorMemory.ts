import type { ModChoices } from "../../types";

/** What the page to create mods remembers between visits. */
export interface CreatorMemory {
  author: string;
  /** The folder with the files of each game. */
  folders: Record<string, string>;
  /** What the player chose for the mod of that folder. */
  choices: Record<string, ModChoices>;
}

const storageKey = "moogle-workshop.creator.v1";
const nothing: CreatorMemory = { author: "", folders: {}, choices: {} };

function isText(value: unknown, max: number): value is string {
  return typeof value === "string" && value.length > 0 && value.length <= max;
}

function readChoices({ groups, needs }: Partial<ModChoices>): ModChoices {
  return {
    groups: Object.fromEntries(Object.entries(groups ?? {}).filter(([, group]) => isText(group, 60))),
    needs: Array.isArray(needs) ? needs.filter((name) => isText(name, 200)) : [],
  };
}

export function readMemory(raw: string | null): CreatorMemory {
  try {
    const { author, folders, choices } = JSON.parse(raw ?? "{}") as Partial<CreatorMemory>;
    return {
      author: typeof author === "string" ? author.slice(0, 80) : "",
      folders: Object.fromEntries(Object.entries(folders ?? {}).filter(([, folder]) => isText(folder, 4096))),
      choices: Object.fromEntries(Object.entries(choices ?? {}).map(([game, chosen]) => [game, readChoices(chosen)])),
    };
  } catch { return nothing; }
}

export function loadMemory(): CreatorMemory {
  try { return readMemory(localStorage.getItem(storageKey)); }
  catch { return nothing; }
}

function save(memory: CreatorMemory) {
  try { localStorage.setItem(storageKey, JSON.stringify(memory)); }
  catch { /* The page also works without memory. */ }
}

/** Another folder is another mod, so its choices are forgotten. Null also forgets the folder. */
export function rememberFolder(game: string, folder: string | null) {
  const memory = loadMemory();
  if (memory.folders[game] === folder) return;
  const { folders: { [game]: _folder, ...folders }, choices: { [game]: _chosen, ...choices } } = memory;
  save({ ...memory, folders: folder === null ? folders : { ...folders, [game]: folder }, choices });
}

export function rememberChoices(game: string, { groups, needs }: ModChoices) {
  const memory = loadMemory();
  save({ ...memory, choices: { ...memory.choices, [game]: { groups, needs } } });
}

export function rememberAuthor(author: string) {
  save({ ...loadMemory(), author: author.trim() });
}
