import { currentLocale, t } from "../../i18n";
import { shortGameLabels } from "../../shared/gameLabels";
import type { ComputerSaves, FoundSaves, SaveFile, SaveKind, SaveSlot } from "../../types";

/** A file with saves. `found` is null in the ones that the player opens. */
export interface SaveSource {
  file: SaveFile;
  title: string;
  found: FoundSaves | null;
}

/** A file that the player opened, and what was chosen to open it. */
export interface OpenedSaves {
  from: string;
  file: SaveFile;
}

/** The name of a port already says that it is one. */
const storeNames = {
  steam: "Steam", epic: "Epic", microsoft: "Microsoft Store", melonmix: "KHMelonMix", port: null,
} as const;

function foundTitle(found: FoundSaves, all: readonly FoundSaves[]): string {
  const { game, store, profile, account } = found;
  const hasTwin = all.some((other) => other !== found
    && other.game === game && other.store === store && other.profile === profile);
  const which = store === "port" ? t("Partidas {numbers}", { numbers: account }) : account;
  return [shortGameLabels[game] ?? game, storeNames[store], profile, hasTwin && which].filter(Boolean).join(" · ");
}

function openedTitle({ from, file }: OpenedSaves): string {
  const name = from.split(/[\\/]/).filter(Boolean).at(-1) ?? from;
  return file.game ? `${shortGameLabels[file.game] ?? file.game} · ${name}` : name;
}

/** The files of this computer go first. */
export function allSources(computer: ComputerSaves | null, opened: readonly OpenedSaves[]): SaveSource[] {
  const saves = computer?.saves ?? [];
  const own = new Set(saves.map(({ file }) => file.path));
  return [
    ...saves.map((found) => ({ file: found.file, title: foundTitle(found, saves), found })),
    ...opened.filter(({ file }) => !own.has(file.path)).map((one) => ({
      file: one.file, title: openedTitle(one), found: null,
    })),
  ];
}

/** Whether a save could go to this file, when the file has room for it. */
export function isForGame(file: SaveFile, slot: SaveSlot): boolean {
  return file.game ? file.game === slot.game : slotsToReplace(file, slot).length > 0;
}

/** The saves that can leave their place to `slot`. */
export function slotsToReplace(file: SaveFile, slot: SaveSlot): SaveSlot[] {
  return file.slots.filter((other) => other.kind === slot.kind && other.problem === null);
}

export function playTime(seconds: number): string {
  const minutes = Math.floor(seconds / 60);
  return t("{hours} h {minutes} min", { hours: Math.floor(minutes / 60), minutes: minutes % 60 });
}

/** Its number in the game. A save that is alone in its file does not have one. */
function numberTitle({ number, name, kind }: SaveSlot): string {
  if (kind === "kh02" && number === 0) return t("Guardado automático");
  if (number !== null) return t("Partida {number}", { number });
  // This game only has one for each account.
  if (kind === "melody") return t("Tu partida");
  // Some computers hide the number of the first save.
  return name.includes("?") ? t("Partida sin número") : name.split("/").at(-1) ?? name;
}

export function slotTitle(slot: SaveSlot): string {
  const { summary } = slot;
  const title = numberTitle(slot);
  const where = summary.place ?? (summary.day !== null && t("Día {day}", { day: summary.day }));
  return where ? `${title} · ${where}` : title;
}

/** What the file of a save alone is called. Other programs look at how it ends. */
export function fileNameOf({ name, kind }: SaveSlot): string {
  const own = name.split("/").at(-1) ?? name;
  return kind === "days" || kind === "recoded" ? `${own}.sav` : own;
}

/** These games already write the time of the clock that the player saw. */
const withLocalTime: readonly SaveKind[] = ["kh02", "kh3"];

/** What helps to know which save it is. */
export function slotDetails({ summary, modified, game, kind }: SaveSlot, withGame: boolean): string {
  const timeZone = withLocalTime.includes(kind) ? "UTC" : undefined;
  const date = modified !== null && modified > 0
    && new Date(modified * 1000).toLocaleString(currentLocale(), { dateStyle: "medium", timeStyle: "short", timeZone });
  return [
    withGame && (shortGameLabels[game] ?? game),
    summary.character,
    summary.level !== null && t("Nivel {level}", { level: summary.level }),
    summary.munny !== null && t("{munny} munny", { munny: summary.munny.toLocaleString(currentLocale()) }),
    summary.seconds !== null && summary.seconds > 0 && playTime(summary.seconds),
    date,
  ].filter(Boolean).join(" · ");
}
