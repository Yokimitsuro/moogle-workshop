/** What the page to create mods remembers between visits. */
export interface CreatorMemory {
  author: string;
  /** The folder with the files of each game. */
  folders: Record<string, string>;
}

const storageKey = "moogle-workshop.creator.v1";
const nothing: CreatorMemory = { author: "", folders: {} };

export function readMemory(raw: string | null): CreatorMemory {
  try {
    const { author, folders } = JSON.parse(raw ?? "{}") as Partial<CreatorMemory>;
    return {
      author: typeof author === "string" ? author.slice(0, 80) : "",
      folders: Object.fromEntries(Object.entries(folders ?? {})
        .filter(([, folder]) => typeof folder === "string" && folder.length > 0 && folder.length <= 4096)),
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

/** Null forgets the folder of the game. */
export function rememberFolder(game: string, folder: string | null) {
  const { author, folders: { [game]: _old, ...others } } = loadMemory();
  save({ author, folders: folder === null ? others : { ...others, [game]: folder } });
}

export function rememberAuthor(author: string) {
  save({ ...loadMemory(), author: author.trim() });
}
