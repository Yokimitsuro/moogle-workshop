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

/** The one of Game Boy Advance is not a game of the library, so only its saves need a name. */
const gameLabel = (game: string) => game === "kh-chain-of-memories" ? "CoM" : shortGameLabels[game] ?? game;

/** The games as they were before Final Mix. */
const originals: readonly SaveKind[] = ["kh1-first", "kh2-first", "kh2-japan", "bbs-first"];

/** The files where a game has all its saves are never of these versions. */
const onlyInTheirConsole: readonly SaveKind[] = [...originals, "ddd3ds"];

/** The game of a save, in few letters. */
function gameOf({ game, kind }: SaveSlot): string {
  const label = gameLabel(game);
  return originals.includes(kind) ? t("{game} original", { game: label }) : label;
}

/** The name of a port already says that it is one. */
const storeNames = {
  steam: "Steam", epic: "Epic", microsoft: "Microsoft Store", melonmix: "KHMelonMix", port: null,
} as const;

/** The launcher of 1.5+2.5 on Steam opens these with KHMelonMix, that then has other saves. */
const ofNintendoDs = ["kh-358-2-days", "kh-recoded"];

function placeOf({ game, store }: FoundSaves): string | null {
  const isFromLauncher = store === "steam" && ofNintendoDs.includes(game);
  return isFromLauncher ? `${storeNames.melonmix} · ${storeNames.steam}` : storeNames[store];
}

function foundTitle(found: FoundSaves, all: readonly FoundSaves[]): string {
  const { game, store, profile, account } = found;
  const hasTwin = all.some((other) => other !== found
    && other.game === game && other.store === store && other.profile === profile);
  const which = store === "port" ? t("Partidas {numbers}", { numbers: account }) : account;
  return [gameLabel(game), placeOf(found), profile, hasTwin && which].filter(Boolean).join(" · ");
}

/** Without where it is. Windows uses the other bar. */
const nameInPath = (path: string) => path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;

function openedTitle({ from, file }: OpenedSaves): string {
  const name = nameInPath(from);
  const games = new Set(file.game ? [gameLabel(file.game)] : file.slots.map(gameOf));
  return games.size === 1 ? `${[...games].join()} · ${name}` : name;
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

const ofKh3: readonly SaveKind[] = ["kh3", "kh3-ps4"];

/** Whether a save of one kind can take the place of one of the other. */
const canReplace = (one: SaveKind, other: SaveKind) =>
  one === other || ofKh3.includes(one) && ofKh3.includes(other);

/** Whether a save could go to this file, when the file has room for it. */
export function isForGame(file: SaveFile, slot: SaveSlot): boolean {
  if (slotsToReplace(file, slot).length > 0) return true;
  return file.game === slot.game && !onlyInTheirConsole.includes(slot.kind);
}

/** Whether a file has saves of the same game, but of a version that does not understand `slot`. */
export function isOfOtherVersion(file: SaveFile, slot: SaveSlot): boolean {
  return file.slots.some(({ game, kind }) => game === slot.game && !canReplace(slot.kind, kind));
}

/** The saves that can leave their place to `slot`. */
export function slotsToReplace(file: SaveFile, slot: SaveSlot): SaveSlot[] {
  return file.slots.filter((other) => canReplace(slot.kind, other.kind) && other.problem === null);
}

/** Whether a file has a free place for `slot`. */
export const hasRoom = (file: SaveFile, slot: SaveSlot) => file.newSlot === slot.kind;

/** The saves of `file` that can leave their place to the one of `from`. It cannot take its own. */
export function placesIn(file: SaveFile, slot: SaveSlot, from: SaveFile): SaveSlot[] {
  return slotsToReplace(file, slot).filter(({ name }) => file.path !== from.path || name !== slot.name);
}

export function canReceive(file: SaveFile, slot: SaveSlot, from: SaveFile): boolean {
  return !file.readOnly && (hasRoom(file, slot) || placesIn(file, slot, from).length > 0);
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

/** Where the player was: a world, or a day in the games that count them. */
export function slotPlace({ summary }: SaveSlot): string | null {
  return summary.place ?? (summary.day === null ? null : t("Día {day}", { day: summary.day }));
}

export function slotTitle(slot: SaveSlot): string {
  const title = numberTitle(slot);
  const where = slotPlace(slot);
  return where ? `${title} · ${where}` : title;
}

/** Why a save cannot be used. Null when it can. */
export function slotProblem({ problem }: SaveSlot): string | null {
  if (problem === "damaged") return t("Esta partida está dañada.");
  if (problem === "other-version") return t("Es de una versión del juego que no se puede usar aquí.");
  return null;
}

/** What the file of a save alone is called. Other programs look at how it ends. */
export function fileNameOf({ name, kind }: SaveSlot): string {
  const own = name.split("/").at(-1) ?? name;
  // All the saves of the cartridge go together.
  if (kind === "com" || kind === "com-riku") return "khcom.sav";
  // On a Switch 2 it is compressed, and alone it is not.
  if (kind === "kh3") return own.replace(/\.z$/, ".bin");
  return kind === "days" || kind === "recoded" ? `${own}.sav` : own;
}

/** These games already write the time of the clock that the player saw. */
const withLocalTime: readonly SaveKind[] = ["kh02", "kh3", "kh3-ps4"];

/** What helps to know which save it is. */
export function slotDetails(slot: SaveSlot, withGame: boolean): string {
  const { summary, modified, kind } = slot;
  const timeZone = withLocalTime.includes(kind) ? "UTC" : undefined;
  const date = modified !== null && modified > 0
    && new Date(modified * 1000).toLocaleString(currentLocale(), { dateStyle: "medium", timeStyle: "short", timeZone });
  return [
    withGame && gameOf(slot),
    summary.character,
    summary.level !== null && t("Nivel {level}", { level: summary.level }),
    summary.munny !== null && t("{munny} munny", { munny: summary.munny.toLocaleString(currentLocale()) }),
    summary.seconds !== null && summary.seconds > 0 && playTime(summary.seconds),
    date,
  ].filter(Boolean).join(" · ");
}
