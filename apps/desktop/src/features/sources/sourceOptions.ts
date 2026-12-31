import { changeOption } from "../../shared/optionGroups";
import type { RepositoryReview } from "../../types";

type Parts = Pick<RepositoryReview, "options" | "downloadSize">;

/** The parts that are marked before asking: the ones that the player already uses. */
export function suggestedOptions(review: Parts): string[] {
  const used = review.options.filter((option) => option.isOn);
  // Two profiles can use different ones of the same group, and only one fits here.
  return used.reduce<string[]>((chosen, option) => changeOption(review.options, chosen, option.id, true), []);
}

/** The bytes to download without the parts that are not marked. */
export function chosenSize(review: Parts, chosen: string[]): number {
  const left = review.options.filter((option) => !chosen.includes(option.id));
  return left.reduce((size, option) => size - option.size, review.downloadSize);
}
