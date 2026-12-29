import { readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { gameLabels } from "../../shared/gameLabels";
import { defaultTheme, gameStyle, mix, readTheme, themeIds, themes, themeStyle, themeTokens } from "./themes";

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((at) => {
    const value = parseInt(hex.slice(at, at + 2), 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
function contrast(a: string, b: string): number {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}

describe("themes", () => {
  it("falls back to the default for unknown or missing choices", () => {
    expect(readTheme("kh2")).toBe("kh2");
    expect(readTheme(null)).toBe(defaultTheme);
    expect(readTheme("toString")).toBe(defaultTheme);
  });

  it("gives every supported game a theme of its own", () => {
    // The PC ports look like the game that they come from.
    const ports: Record<string, string> = { "kh-358-2-days-port": "kh-358-2-days", "kh-coded": "kh-recoded" };
    const style = (gameId: string) => JSON.stringify(gameStyle(gameId));
    const styles = Object.keys(gameLabels).filter((gameId) => !(gameId in ports)).map(style);
    expect(new Set(styles).size).toBe(styles.length);
    for (const [port, original] of Object.entries(ports)) expect(style(port)).toBe(style(original));
    expect(styles).not.toContain(JSON.stringify(themeStyle(defaultTheme)));
  });

  it("names each theme once", () => {
    expect(new Set(themeIds.map((id) => themes[id].name)).size).toBe(themeIds.length);
  });

  it.each(themeIds)("keeps text readable in %s", (id) => {
    const tokens = themeTokens(id);
    for (const surface of ["--bg", "--sunken", "--surface", "--raised", "--hover"] as const) {
      for (const text of ["--text", "--text-soft", "--muted", "--accent"] as const) {
        expect(contrast(tokens[text], tokens[surface]), `${text} on ${surface}`).toBeGreaterThanOrEqual(4.5);
      }
    }
    expect(contrast(tokens["--on-accent"], tokens["--accent"])).toBeGreaterThanOrEqual(4.5);
    expect(contrast(tokens["--on-accent"], tokens["--accent-strong"])).toBeGreaterThanOrEqual(4.5);
    // Library cards put the game's background color on its accent, whatever theme is active.
    expect(contrast(themes[id].background, themes[id].accent)).toBeGreaterThanOrEqual(4.5);
  });

  it("brings a picture of its own for each theme", () => {
    const files = readdirSync(new URL("../../assets/themes/", import.meta.url));
    expect(files.map((file) => file.replace(/\.\w+$/, "")).sort()).toEqual([...themeIds].sort());
    for (const id of themeIds) {
      expect(themeTokens(id)["--theme-art"]).toMatch(new RegExp(`^url\\(".*/${id}\\.(jpg|png)"\\)$`));
      expect(themes[id].focus).toBeGreaterThanOrEqual(0);
      expect(themes[id].focus).toBeLessThanOrEqual(100);
    }
  });

  it("mixes colors", () => {
    expect(mix("#000000", "#ffffff", 0)).toBe("#000000");
    expect(mix("#000000", "#ffffff", 1)).toBe("#ffffff");
    expect(mix("#000000", "#ff8000", 0.5)).toBe("#804000");
  });
});
