import { readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { gameLabels } from "../../shared/gameLabels";
import { contrast } from "./colors";
import { defaultTheme, gameStyle, readTheme, themeIds, themes, themeStyle, themeTokens } from "./themes";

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
});
