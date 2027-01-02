import { currentLocale } from "../../i18n";
import { PRODUCT_NAME } from "../../shared/branding";
import { gameLabels } from "../../shared/gameLabels";
import type { Report } from "../../types";

const NEW_ISSUE = "https://github.com/Yokimitsuro/moogle-workshop/issues/new";
/** Browsers and GitHub cut the addresses that are much longer. */
const LONGEST_ADDRESS = 6000;

export const MOST_PICTURES = 3;
export const MOST_LETTERS = 4000;

/** What the player has written. */
export interface Draft {
  id: string;
  text: string;
  /** Empty when it is not about a game. */
  game: string;
  /** As the page shows them. */
  pictures: string[];
  /** Where the file is, such as a save. */
  file: string | null;
}

export function newDraft(): Draft {
  return { id: crypto.randomUUID(), text: "", game: "", pictures: [], file: null };
}

export function systemName(): string {
  return ["Windows", "Mac", "Linux"].find((name) => navigator.userAgent.includes(name)) ?? "";
}

/** Finds the store of a game, when the player has it. */
export type StoreOf = (game: string) => string | null;

/** What goes with the text of every report. */
export interface About { version: string; storeOf: StoreOf }

/** Everything that is sent. */
export function toReport({ id, text, game, pictures }: Draft, { version, storeOf }: About): Report {
  const store = storeOf(game);
  return {
    id, text: text.trim(), game: game ? gameLabels[game] + (store ? ` (${store})` : "") : null, version, system: systemName(), language: currentLocale(),
    pictures: pictures.map((picture) => picture.slice(picture.indexOf(",") + 1)),
  };
}

/** The page of GitHub with the same text, for when it could not be sent. Pictures and files cannot go in an address. */
export function reportUrl(draft: Draft, about: About): string {
  const report = toReport(draft, about);
  const end = ["", report.game, [`${PRODUCT_NAME} ${about.version}`.trim(), report.system].filter(Boolean).join(" · ")];
  const address = (text: string) =>
    `${NEW_ISSUE}?${new URLSearchParams({ body: [text, ...end].filter((part) => part !== null).join("\n") })}`;
  let letters = [...report.text];
  while (address(letters.join("")).length > LONGEST_ADDRESS) letters = letters.slice(0, letters.length * 0.9);
  return address(letters.join(""));
}
