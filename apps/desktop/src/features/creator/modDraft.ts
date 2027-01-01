import type { ModChoices, ModDetails, ModFolderReview, ModIcon, ModOptionReview, PublishedFiles } from "../../types";
import { isReleaseReady, releaseDraft, type ReleaseDraft } from "./releaseDraft";

/** The mod that the player is making. */
export interface ModDraft extends ModDetails {
  /** Empty until the player chooses one. */
  game: string;
  folder: string | null;
  /** When the files are in a release of GitHub, and not in a folder. */
  release: ReleaseDraft | null;
  icon: ModIcon | null;
  review: ModFolderReview | null;
}

export const emptyDraft: ModDraft = {
  game: "", folder: null, release: null, name: "", author: "", version: "1.0.0", description: "", groups: {}, needs: [],
  icon: null, review: null,
};

/** Another folder is another mod. What the last one said goes away, and what the player wrote stays. */
export function withFolder(draft: ModDraft, folder: string): ModDraft {
  if (draft.folder === folder) return draft;
  const { review } = draft;
  const nothing = review && {
    ...review, name: "", author: null, description: null, icon: null, options: [], groups: {}, needs: [],
  };
  return { ...nothing ? withReview(draft, nothing) : draft, folder, groups: {}, review: null };
}

/** Fills in what the folder says about the mod. What the player wrote stays. */
export function withReview(draft: ModDraft, review: ModFolderReview): ModDraft {
  const before = draft.review;
  const fill = (written: string, old: string | null | undefined, next: string | null) =>
    !written.trim() || written === old ? next ?? "" : written;
  const isOldIcon = !draft.icon || draft.icon.path === before?.icon?.path;
  return {
    ...draft,
    review,
    name: fill(draft.name, before?.name, review.name),
    author: fill(draft.author, before?.author, review.author),
    description: fill(draft.description, before?.description, review.description),
    groups: { ...review.groups, ...draft.groups },
    needs: draft.needs.join() === (before?.needs ?? []).join() ? review.needs : draft.needs,
    icon: isOldIcon ? review.icon : draft.icon,
  };
}

/** A mod with the files of a release. What the player wrote stays. */
export function withRelease(draft: ModDraft, found: PublishedFiles): ModDraft {
  const name = draft.name.trim() ? draft.name : found.repository.split("/")[1];
  return { ...draft, name, release: releaseDraft(found, draft.release) };
}

/** Whether there is anything to put in the mod. */
export function hasFiles(review: ModFolderReview | null): boolean {
  return !!review && [review, ...review.options].some((part) => part.files.length > 0);
}

export function canCreate(draft: ModDraft): boolean {
  const isReady = draft.release ? isReleaseReady(draft.release) : !!draft.folder && hasFiles(draft.review);
  return isReady && !!draft.name.trim() && !!draft.author.trim();
}

/** Adds an option that does not have files yet. */
export function withOption(draft: ModDraft, option: ModOptionReview): ModDraft {
  const { review } = draft;
  if (!review || review.options.some((other) => other.name.toLowerCase() === option.name.toLowerCase())) return draft;
  const options = [...review.options, option].sort((left, right) => left.name < right.name ? -1 : 1);
  return { ...draft, review: { ...review, options } };
}

export function withoutOption(draft: ModDraft, name: string): ModDraft {
  const { review, groups: { [name]: _group, ...groups } } = draft;
  return { ...draft, groups, review: review && { ...review, options: review.options.filter((option) => option.name !== name) } };
}

/** The options with the same group. Capital letters do not make another one. */
export function optionGroups(options: ModOptionReview[], groups: ModChoices["groups"]): { title: string; options: string[] }[] {
  const found = new Map<string, { title: string; options: string[] }>();
  for (const { name } of options) {
    const title = groups[name]?.trim();
    if (!title) continue;
    const group = found.get(title.toLowerCase()) ?? { title, options: [] };
    group.options.push(name);
    found.set(title.toLowerCase(), group);
  }
  return [...found.values()];
}

/** Whether two options that can be on together change the same file. */
export function repeatedInOptions(options: ModOptionReview[], groups: ModChoices["groups"]): boolean {
  const owners = new Map<string, string>();
  return options.some(({ name, files }) => {
    const group = groups[name]?.trim().toLowerCase();
    const owner = group ? "group " + group : "option " + name;
    return files.some((file) => {
      const other = owners.get(file);
      owners.set(file, owner);
      return other !== undefined && other !== owner;
    });
  });
}

/** A name that Windows accepts for the file. */
export function modFileName(draft: ModDraft): string {
  const name = `${draft.name.trim()} ${draft.version.trim()}`.replace(/[<>:"/\\|?*]+/g, "-");
  return `${name.trim()}.khmod`;
}
