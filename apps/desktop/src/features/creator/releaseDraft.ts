import type { PublishedFiles, ReleaseModFile } from "../../types";
import { gitHubRepository } from "../sources/externalSources";

/** What the mod does with a file of the release. The name and the group are only for the optional ones. */
export interface FileUse {
  kind: "always" | "optional" | "unused";
  option: string;
  group: string;
}

/** A release, and what the mod does with each file. */
export interface ReleaseDraft extends PublishedFiles {
  uses: Record<string, FileUse>;
}

/** A part that the player can choose. It can have several files. */
export interface ReleaseOption {
  id: string;
  name: string;
  size: number;
  group: string | null;
}

/** In the other games, the `mod.yml` also has to say where each file goes. */
const gamesWithRelease = [
  "kh-0.2-birth-by-sleep", "kh3-remind", "kh-melody-of-memory", "kh-358-2-days-port", "kh-coded",
];

export function canUseRelease(game: string): boolean {
  return gamesWithRelease.includes(game);
}

/** The `author/repository` of the address of a repository, or of one of its releases. */
export function releaseRepository(text: string): string | null {
  const inside = /^\s*(?:https?:\/\/)?(?:www\.)?github\.com\/([^/?#\s]+)\/([^/?#\s]+)/i.exec(text);
  return gitHubRepository(inside ? `${inside[1]}/${inside[2]}` : text);
}

/** `Opening_Song.zip` is "Opening Song" until the author writes another name. */
function readableName(file: string): string {
  return file.replace(/\.[^.]+$/, "").replace(/[-_.\s]+/g, " ").trim().slice(0, 60);
}

/** Reading it again keeps what the author chose for the files that are still there. */
export function releaseDraft(found: PublishedFiles, before: ReleaseDraft | null): ReleaseDraft {
  const old = before?.repository === found.repository ? before.uses : {};
  const use = (name: string): FileUse => old[name] ?? { kind: "always", option: readableName(name), group: "" };
  return { ...found, uses: Object.fromEntries(found.files.map(({ name }) => [name, use(name)])) };
}

const sameName = (left: string, right: string) => left.trim().toLowerCase() === right.trim().toLowerCase();

/** The parts that the player can choose. The files with the same name are one part. */
export function releaseOptions({ files, uses }: ReleaseDraft): ReleaseOption[] {
  const options: ReleaseOption[] = [];
  for (const { name: file, size } of files) {
    const { kind, option, group } = uses[file];
    const name = option.trim();
    if (kind !== "optional" || !name) continue;
    const found = options.find((other) => sameName(other.name, name));
    if (found) found.size += size;
    else {
      // Capital letters do not make another group.
      const known = options.find((other) => other.group && sameName(other.group, group));
      options.push({ id: name, name, size, group: known?.group ?? (group.trim() || null) });
    }
  }
  return options;
}

/** The first file of the same part, when this is not the first one. */
export function firstOfPart({ files, uses }: ReleaseDraft, file: string): string | null {
  const first = files.find(({ name }) => uses[name].kind === "optional" && sameName(uses[name].option, uses[file].option));
  return first && first.name !== file && uses[file].option.trim() ? first.name : null;
}

/** The files that the mod uses, for its `mod.yml`. */
export function releaseFiles(release: ReleaseDraft): ReleaseModFile[] {
  const options = releaseOptions(release);
  return release.files.filter(({ name }) => release.uses[name].kind !== "unused").map(({ name }) => {
    const { kind, option } = release.uses[name];
    const part = kind === "optional" ? options.find((other) => sameName(other.name, option)) : undefined;
    return { name, option: part?.name ?? null };
  });
}

/** Whether the mod has any file, and a name for each part. */
export function isReleaseReady({ files, uses }: ReleaseDraft): boolean {
  const used = files.map(({ name }) => uses[name]).filter(({ kind }) => kind !== "unused");
  return used.length > 0 && used.every(({ kind, option }) => kind === "always" || !!option.trim());
}
