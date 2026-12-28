import { getThemeArt } from "../../api/themes";
import { artVariable, currentTheme, themeIds, type ThemeId } from "./themes";
import type { ThemeArt } from "../../types";

type Load = (theme: ThemeId, installations: string[] | null) => Promise<ThemeArt | null>;
type Show = (theme: ThemeId, image: string) => void;

const show: Show = (theme, image) =>
  document.documentElement.style.setProperty(artVariable(theme), image);

/** Keeps the pictures of a session; one that cannot be loaded leaves only the theme's colors. */
export function createArtworkLoader(load: Load, display: Show) {
  const settled = new Set<ThemeId>();
  let queue = Promise.resolve();

  async function run(installations: string[] | null) {
    const active = currentTheme();
    for (const theme of [active, ...themeIds.filter((id) => id !== active)]) {
      if (settled.has(theme)) continue;
      try {
        const art = await load(theme, installations);
        if (!art || !/^data:image\/(?:png|jpeg);base64,[A-Za-z0-9+/=]+$/.test(art.url)) continue;
        display(theme, `url("${art.url}")`);
        if (!art.replaceable) settled.add(theme);
      } catch { /* Offline or unreadable. The next detection tries again. */ }
    }
  }

  /** `null` shows stored pictures only; a list of folders also looks for the missing ones. */
  return (installations: string[] | null) => (queue = queue.then(() => run(installations)));
}

export const loadArtwork = createArtworkLoader(getThemeArt, show);
