import { contrast, fromHsl, isColor, mix, toHsl } from "./colors";
import type { Palette } from "./themes";

/** The theme that the player makes with a picture. */
export interface CustomTheme {
  /** The picture itself, as a `data:` address. */
  picture: string;
  /** The color that the player chose, or the main one of the picture. */
  accent: string;
  glow: string;
  /** How light the brightest places of the picture are. */
  light: string;
  /** Its width divided by its height. */
  ratio: number;
  /** The picture fills the window. Otherwise it is only in the corner, as in the other themes. */
  wide: boolean;
}

export const customStorageKey = "moogle-workshop.theme.custom";

/** The text that is hardest to read on top of the picture. */
const MUTED = "#adb6c9";
/** With this much background on top, even a white picture is dark enough for the text. */
const FULL_VEIL = 0.8;
const EASY_TO_READ = 4.6;

/** Only the ones that the application has made, never an address of somewhere else. */
export function isPicture(value: unknown): value is string {
  return typeof value === "string" && /^data:image\/(jpeg|png|webp);base64,[\w+/=]+$/.test(value);
}

export function readCustomTheme(raw: string | null): CustomTheme | null {
  try {
    const { picture, accent, glow, light, ratio, wide } = JSON.parse(raw ?? "null") as CustomTheme;
    const isComplete = isPicture(picture) && [accent, glow, light].every(isColor) && ratio > 0 && Number.isFinite(ratio);
    return isComplete ? { picture, accent, glow, light, ratio, wide: wide !== false } : null;
  } catch { return null; }
}

/** Dark colors of the same hue, and the accent as light as it needs to be. */
export function customPalette({ accent: chosen, glow, light, ratio }: Omit<CustomTheme, "picture" | "wide">): Palette {
  const { hue, saturation } = toHsl(chosen);
  const background = fromHsl({ hue, saturation: Math.min(saturation, 0.5), lightness: 0.045 });
  const surface = fromHsl({ hue, saturation: Math.min(saturation, 0.38), lightness: 0.11 });
  const behindText = (veil: number) => mix(background, light, 1 - veil);
  // A dark picture needs less background on top, so it is seen better.
  let veil = 0.45;
  while (veil < FULL_VEIL && contrast(MUTED, behindText(veil)) < EASY_TO_READ) veil = Math.min(FULL_VEIL, veil + 0.05);
  const isReadable = (color: string) =>
    [mix(surface, color, 0.16), behindText(veil)].every((behind) => contrast(color, behind) >= EASY_TO_READ);
  let accent = chosen;
  for (let white = 0.05; !isReadable(accent) && white <= 1; white += 0.05) accent = mix(chosen, "#ffffff", white);
  // The corner is 480 pixels wide and at least 350 high, with the middle of the picture.
  const width = Math.max(480, Math.round(350 * ratio));
  const corner = `right ${Math.round((480 - width) / 2)}px top 0 / ${width}px`;
  return { name: "", background, surface, accent, glow, focus: 30, corner, veil };
}
