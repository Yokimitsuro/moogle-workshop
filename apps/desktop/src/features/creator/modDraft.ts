import type { ModDetails, ModFolderReview, ModIcon, ModOptionReview } from "../../types";

/** The mod that the player is making. */
export interface ModDraft extends ModDetails {
  /** Empty until the player chooses one. */
  game: string;
  folder: string | null;
  icon: ModIcon | null;
  review: ModFolderReview | null;
}

export const emptyDraft: ModDraft = {
  game: "", folder: null, name: "", author: "", version: "1.0.0", description: "", icon: null, review: null,
};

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
    icon: isOldIcon ? review.icon : draft.icon,
  };
}

/** Whether there is anything to put in the mod. */
export function hasFiles(review: ModFolderReview | null): boolean {
  return !!review && [review, ...review.options].some((part) => part.files.length > 0);
}

export function canCreate(draft: ModDraft): boolean {
  return !!draft.folder && hasFiles(draft.review) && !!draft.name.trim() && !!draft.author.trim();
}

/** Adds an option that does not have files yet. */
export function withOption(draft: ModDraft, option: ModOptionReview): ModDraft {
  const { review } = draft;
  if (!review || review.options.some((other) => other.name.toLowerCase() === option.name.toLowerCase())) return draft;
  const options = [...review.options, option].sort((left, right) => left.name < right.name ? -1 : 1);
  return { ...draft, review: { ...review, options } };
}

/** Whether two options change the same file. */
export function repeatedInOptions(options: ModOptionReview[]): boolean {
  const files = options.flatMap((option) => option.files);
  return new Set(files).size < files.length;
}

/** A name that Windows accepts for the file. */
export function modFileName(draft: ModDraft): string {
  const name = `${draft.name.trim()} ${draft.version.trim()}`.replace(/[<>:"/\\|?*]+/g, "-");
  return `${name.trim()}.khmod`;
}
