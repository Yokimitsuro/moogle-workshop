import { describe, expect, it } from "vitest";
import { contrast, fromHsl, isColor, mix, toHsl } from "./colors";

describe("colors", () => {
  it("mixes colors", () => {
    expect(mix("#000000", "#ffffff", 0)).toBe("#000000");
    expect(mix("#000000", "#ffffff", 1)).toBe("#ffffff");
    expect(mix("#000000", "#ff8000", 0.5)).toBe("#804000");
  });

  it("changes a color to its hue and back", () => {
    for (const color of ["#000000", "#ffffff", "#808080", "#ff0000", "#2fb2f5", "#f57cb8", "#35d0ab"]) {
      expect(fromHsl(toHsl(color))).toBe(color);
    }
    expect(toHsl("#00ff00").hue).toBe(120);
  });

  it("measures how easy to read a text is", () => {
    expect(contrast("#000000", "#ffffff")).toBeCloseTo(21);
    expect(contrast("#123456", "#123456")).toBe(1);
  });

  it("knows what is a color", () => {
    expect(isColor("#A0b1c2")).toBe(true);
    for (const other of ["red", "#fff", "#12345g", "#1234567", "", null, 5]) expect(isColor(other)).toBe(false);
  });
});
