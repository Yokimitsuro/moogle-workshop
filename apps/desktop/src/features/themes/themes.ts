import { useSyncExternalStore, type CSSProperties } from "react";
import { mix, triplet } from "./colors";
import { customPalette, customStorageKey, readCustomTheme, type CustomTheme } from "./customTheme";

export interface Palette {
  /** Game titles are proper names and are not translated. */
  name: string;
  background: string;
  surface: string;
  /** Actions, selection and focus. Always light enough for dark text on top. */
  accent: string;
  /** Second color, used only for decoration. */
  glow: string;
  /** Which part of the picture stays visible in a low frame: 0 is its top, 100 its bottom. */
  focus: number;
  /** Place and width of the picture behind the page. By default it fills the top right corner. */
  corner?: string;
  /** How much background is on top of a picture that fills the window. */
  veil?: number;
}

/** Accents follow the official logo of each game; surfaces and glows, its logo or artwork. */
export const themes = {
  moogle: { name: "Moogle Workshop", background: "#080b14", surface: "#191527", accent: "#b99cff", glow: "#ff5a50", focus: 33, corner: "right 190px top 26px / 215px" },
  kh1: { name: "Kingdom Hearts", background: "#040d1c", surface: "#0b1c36", accent: "#2fb2f5", glow: "#f2c14e", focus: 18 },
  com: { name: "Chain of Memories", background: "#081120", surface: "#13233a", accent: "#c3d3e0", glow: "#e0d3a0", focus: 36, corner: "right 0 top -90px / 480px" },
  "v-cast": { name: "V CAST", background: "#05070b", surface: "#111a26", accent: "#2fdcff", glow: "#c3200a", focus: 0 },
  kh2: { name: "Kingdom Hearts II", background: "#060a1c", surface: "#101a3a", accent: "#7698ff", glow: "#f0c36a", focus: 72 },
  days: { name: "358/2 Days", background: "#130706", surface: "#28110d", accent: "#ff7551", glow: "#ffb45a", focus: 10 },
  bbs: { name: "Birth by Sleep", background: "#07121f", surface: "#122640", accent: "#a3d3ff", glow: "#5a8ebe", focus: 38 },
  coded: { name: "Re:coded", background: "#0f0c05", surface: "#221c0c", accent: "#f0d23f", glow: "#c08a2e", focus: 25 },
  ddd: { name: "Dream Drop Distance", background: "#150812", surface: "#2a1023", accent: "#f57cb8", glow: "#578ebd", focus: 0 },
  kh02: { name: "0.2 Birth by Sleep", background: "#070a12", surface: "#131b2c", accent: "#86a9dd", glow: "#6a5bb8", focus: 38, corner: "right 0 top -120px / 480px" },
  chi: { name: "Kingdom Hearts χ", background: "#04110e", surface: "#0b231d", accent: "#35d0ab", glow: "#9a74c4", focus: 60, corner: "right 0 top -60px / 480px" },
  "fragmented-keys": { name: "Fragmented Keys", background: "#0e0b19", surface: "#1e1932", accent: "#d3b8f2", glow: "#f1719f", focus: 0 },
  kh3: { name: "Kingdom Hearts III", background: "#08090d", surface: "#17181f", accent: "#aaaef0", glow: "#d9a066", focus: 10 },
  "dark-road": { name: "Dark Road", background: "#0c0b10", surface: "#1b1922", accent: "#8fc7bd", glow: "#9b4a55", focus: 25 },
  melody: { name: "Melody of Memory", background: "#14070c", surface: "#2a1119", accent: "#e6b97c", glow: "#c2485a", focus: 10 },
  "missing-link": { name: "Missing-Link", background: "#0b0e11", surface: "#1a2026", accent: "#d2c28c", glow: "#7e98a5", focus: 100, corner: "right 0 top -110px / 480px" },
} satisfies Record<string, Palette>;

type OwnTheme = keyof typeof themes;
/** `custom` is the one with the picture of the player. */
export type ThemeId = OwnTheme | "custom";
export const themeIds = Object.keys(themes) as OwnTheme[];
export const defaultTheme: ThemeId = "moogle";
const themeStorageKey = "moogle-workshop.theme";

const gameThemes: Record<string, ThemeId> = {
  "kh1-final-mix": "kh1",
  "kh-re-chain-of-memories": "com",
  "kh2-final-mix": "kh2",
  "kh-birth-by-sleep-final-mix": "bbs",
  "kh-dream-drop-distance-hd": "ddd",
  "kh-0.2-birth-by-sleep": "kh02",
  "kh3-remind": "kh3",
  "kh-358-2-days": "days",
  "kh-recoded": "coded",
  "kh-melody-of-memory": "melody",
  "kh-missing-link": "missing-link",
  "kh-358-2-days-port": "days",
  "kh-coded": "coded",
};

/** One picture for each theme, named after it. */
const pictures = import.meta.glob<string>("../../assets/themes/*.{jpg,png}", { eager: true, import: "default", query: "?url" });
const addresses = new Map(Object.entries(pictures).map(([path, url]) => [path.replace(/^.*\/|\.\w+$/g, ""), url]));
const artwork = (id: ThemeId, custom: CustomTheme | null) =>
  `url("${id === "custom" && custom ? custom.picture : addresses.get(id)}")`;
const paletteOf = (id: ThemeId, custom: CustomTheme | null): Palette =>
  id !== "custom" ? themes[id] : custom ? customPalette(custom) : themes[defaultTheme];

/** Every color used by the stylesheet. Text keeps the same contrast in all themes. */
export function themeTokens(id: ThemeId, custom: CustomTheme | null = null): Record<`--${string}`, string> {
  const { background, surface, accent, glow, corner, veil } = paletteOf(id, custom);
  return {
    "--bg": background,
    "--bg-rgb": triplet(background),
    "--sunken": mix(background, "#000000", 0.25),
    "--surface": surface,
    "--surface-rgb": triplet(surface),
    "--raised": mix(surface, "#ffffff", 0.055),
    "--hover": mix(surface, accent, 0.16),
    "--line": mix(surface, "#ffffff", 0.11),
    "--line-strong": mix(surface, accent, 0.36),
    "--text": mix("#f6f8fd", accent, 0.04),
    "--text-soft": mix("#d2d9e8", accent, 0.07),
    "--muted": mix("#adb6c9", accent, 0.08),
    "--accent": accent,
    "--accent-rgb": triplet(accent),
    "--accent-strong": mix(accent, "#ffffff", 0.22),
    "--on-accent": mix(background, "#000000", 0.2),
    "--glow-rgb": triplet(glow),
    "--theme-art": artwork(id, custom),
    "--theme-veil": String(veil ?? 1),
    "--theme-art-corner": corner ?? "right 0 top 0 / 480px",
  };
}

/** Colors one element with a theme that need not be the active one. */
export function themeStyle(id: ThemeId): CSSProperties {
  const { custom } = current;
  const { background, accent, glow, focus } = paletteOf(id, custom);
  return {
    "--game-bg": background,
    "--game-accent": accent,
    "--game-accent-rgb": triplet(accent),
    "--game-glow-rgb": triplet(glow),
    "--game-art": artwork(id, custom),
    "--game-art-y": `${focus}%`,
  } as CSSProperties;
}

/** Colors one library card or badge after its own game. */
export function gameStyle(gameId: string): CSSProperties {
  return themeStyle(gameThemes[gameId] ?? defaultTheme);
}

export function readTheme(value: string | null, custom: CustomTheme | null = null): ThemeId {
  if (value === "custom" && custom) return value;
  return themeIds.find((id) => id === value) ?? defaultTheme;
}

interface Chosen {
  theme: ThemeId;
  custom: CustomTheme | null;
}

function load(): Chosen {
  try {
    const custom = readCustomTheme(globalThis.localStorage?.getItem(customStorageKey) ?? null);
    return { theme: readTheme(globalThis.localStorage?.getItem(themeStorageKey) ?? null, custom), custom };
  } catch { return { theme: defaultTheme, custom: null }; }
}

let current = load();
const listeners = new Set<() => void>();

function apply() {
  if (typeof document !== "undefined") {
    const { theme, custom } = current;
    const root = document.documentElement;
    root.dataset.theme = theme;
    root.dataset.themeArt = theme === "custom" && custom?.wide ? "wide" : "corner";
    for (const [token, value] of Object.entries(themeTokens(theme, custom))) root.style.setProperty(token, value);
  }
  for (const listener of listeners) listener();
}

export function setTheme(next: ThemeId) {
  current = { ...current, theme: readTheme(next, current.custom) };
  try { globalThis.localStorage?.setItem(themeStorageKey, current.theme); }
  catch { /* The theme still applies for this session. */ }
  apply();
}

/** Saves the theme of the player and uses it. Null removes it. Returns false if it does not fit. */
export function setCustom(custom: CustomTheme | null): boolean {
  try {
    if (custom) globalThis.localStorage?.setItem(customStorageKey, JSON.stringify(custom));
    else globalThis.localStorage?.removeItem(customStorageKey);
  } catch { return false; }
  current = { ...current, custom };
  setTheme(custom ? "custom" : defaultTheme);
  return true;
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

// Imported before the first render, so the interface never flashes another theme.
if (typeof window !== "undefined") apply();

export function useTheme() {
  const chosen = useSyncExternalStore(subscribe, () => current, () => current);
  return { ...chosen, setTheme, setCustom };
}
