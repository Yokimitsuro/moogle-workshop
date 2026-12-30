import { describe, expect, it } from "vitest";
import { contrast, mix } from "./colors";
import { customPalette, readCustomTheme, type CustomTheme } from "./customTheme";
import { defaultTheme, readTheme, themeTokens } from "./themes";

const custom: CustomTheme = {
  picture: "data:image/jpeg;base64,/9j/4AAQ", accent: "#2fb2f5", glow: "#f2c14e", light: "#ffffff", ratio: 1.5, wide: true,
};

describe("the theme of the player", () => {
  it("is read as it was saved", () => {
    expect(readCustomTheme(JSON.stringify(custom))).toEqual(custom);
    expect(readCustomTheme(JSON.stringify({ ...custom, wide: false }))?.wide).toBe(false);
  });

  it("is ignored when something is wrong", () => {
    const wrong = [
      { ...custom, picture: "https://example.com/a.jpg" },
      { ...custom, picture: 'data:image/jpeg;base64,AA"); color: red' },
      { ...custom, picture: "data:image/svg+xml;base64,AAAA" },
      { ...custom, accent: "red" },
      { ...custom, glow: undefined },
      { ...custom, light: "white" },
      { ...custom, ratio: 0 },
      { ...custom, ratio: "wide" },
    ];
    for (const raw of [null, "", "{", "null", "5", ...wrong.map((theme) => JSON.stringify(theme))]) {
      expect(readCustomTheme(raw)).toBeNull();
    }
  });

  it("can only be chosen when there is a picture", () => {
    expect(readTheme("custom", custom)).toBe("custom");
    expect(readTheme("custom")).toBe(defaultTheme);
  });

  it("shows its picture", () => {
    expect(themeTokens("custom", custom)["--theme-art"]).toBe(`url("${custom.picture}")`);
  });

  it.each(["#ffffff", "#b0b0b0", "#606060", "#101010"].flatMap((light) => ["#000000", "#ffffff", "#808080", "#ff0000", "#00ff00", "#0000ff", "#ffff00", "#ff00ff", "#40120a", "#101a3a"]
    .map((accent) => [accent, light])))(
    "keeps text readable with %s on a picture of %s", (accent, light) => {
      const tokens = themeTokens("custom", { ...custom, accent, light });
      const picture = mix(tokens["--bg"], light, 1 - Number(tokens["--theme-veil"]));
      const surfaces = [picture, ...(["--bg", "--sunken", "--surface", "--raised", "--hover"] as const).map((name) => tokens[name])];
      for (const surface of surfaces) {
        for (const text of ["--text", "--text-soft", "--muted", "--accent"] as const) {
          expect(contrast(tokens[text], surface), `${text} on ${surface}`).toBeGreaterThanOrEqual(4.5);
        }
      }
      expect(contrast(tokens["--on-accent"], tokens["--accent"])).toBeGreaterThanOrEqual(4.5);
    });

  it("hides less of a dark picture", () => {
    const veil = (light: string) => customPalette({ ...custom, light }).veil;
    expect(veil("#ffffff")).toBeCloseTo(0.8);
    expect(veil("#101010")).toBeLessThan(0.5);
  });

  it("fills the corner with the middle of the picture", () => {
    expect(customPalette({ ...custom, ratio: 0.5 }).corner).toBe("right 0px top 0 / 480px");
    expect(customPalette({ ...custom, ratio: 2 }).corner).toBe("right -110px top 0 / 700px");
  });

  it("keeps the chosen color when it is easy to read", () => {
    expect(customPalette(custom).accent).toBe(custom.accent);
  });
});
