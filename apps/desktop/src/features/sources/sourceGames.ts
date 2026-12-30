import type { RepositoryReview } from "../../types";

type Games = Pick<RepositoryReview, "detectedGame" | "otherGames" | "isCollection" | "importableGames">;
type IsPlayable = (game: string) => boolean;

/** What the player has to say about the games of a mod. */
export interface GameQuestion {
  /** Null when it can be any game. */
  options: string[] | null;
  /** The mod works in all of them, so more than one can be chosen. */
  several: boolean;
}

/** Null when the mod says its game, as most of them do. */
export function gameQuestion(review: Games): GameQuestion | null {
  if (review.isCollection) return { options: review.importableGames, several: true };
  if (!review.detectedGame) return { options: null, several: false };
  if (review.otherGames.length === 0) return null;
  return { options: [review.detectedGame, ...review.otherGames], several: true };
}

/** The games that are marked before asking. The catalog knows the game that the author wrote there. */
export function suggestedGames(review: Games, isPlayable: IsPlayable, listed: string[] = []): string[] {
  const question = gameQuestion(review);
  if (!question) return review.detectedGame ? [review.detectedGame] : [];
  if (!question.options) return listed.length === 1 ? listed : [];
  const playable = question.options.filter(isPlayable);
  if (playable.length > 0) return playable;
  return review.detectedGame ? [review.detectedGame] : [];
}

/** A mod that goes to the only game that the player has needs no answer. */
export function mustChooseGame(review: Games, isPlayable: IsPlayable): boolean {
  const question = gameQuestion(review);
  if (!question) return false;
  return !review.detectedGame || question.options?.filter(isPlayable).length !== 1;
}

export function toggleGame(chosen: string[], game: string, several: boolean): string[] {
  if (!several) return [game];
  return chosen.includes(game) ? chosen.filter((other) => other !== game) : [...chosen, game];
}
