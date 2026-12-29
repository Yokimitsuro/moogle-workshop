import type { ModDetails, ModFolderReview, ModIcon } from "../../types";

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

export function canCreate(draft: ModDraft): boolean {
  return !!draft.folder && !!draft.review?.files.length && !!draft.name.trim() && !!draft.author.trim();
}

/** A name that Windows accepts for the file. */
export function modFileName(draft: ModDraft): string {
  const name = `${draft.name.trim()} ${draft.version.trim()}`.replace(/[<>:"/\\|?*]+/g, "-");
  return `${name.trim()}.khmod`;
}
