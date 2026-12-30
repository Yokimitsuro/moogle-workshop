import { describe, expect, it } from "vitest";
import { toHsl } from "./colors";
import { brightness, mainColors } from "./picture";

type Color = [number, number, number];
const pixels = (...parts: [number, Color][]) =>
  new Uint8ClampedArray(parts.flatMap(([count, color]) => Array.from({ length: count }, () => [...color, 255]).flat()));

describe("the colors of a picture", () => {
  it("takes the one that stands out, not the most common", () => {
    const { accent, glow } = mainColors(pixels([800, [30, 30, 34]], [150, [20, 90, 220]], [50, [230, 170, 40]]));
    expect(toHsl(accent).hue).toBeGreaterThan(200);
    expect(toHsl(accent).hue).toBeLessThan(230);
    expect(toHsl(glow).hue).toBeGreaterThan(30);
    expect(toHsl(glow).hue).toBeLessThan(55);
  });

  it("uses one color for both when there is only one", () => {
    const { accent, glow } = mainColors(pixels([100, [200, 30, 30]]));
    expect(toHsl(accent).hue).toBeCloseTo(toHsl(glow).hue, 0);
  });

  it("measures the bright places, not a few points", () => {
    expect(brightness(pixels([90, [10, 10, 10]], [10, [200, 200, 200]]))).toBe("#c8c8c8");
    expect(brightness(pixels([99, [10, 10, 10]], [1, [255, 255, 255]]))).toBe("#0a0a0a");
  });

  it("has a quiet color for the pictures without colors", () => {
    const gray = mainColors(pixels([100, [120, 120, 120]]));
    expect(gray).toEqual(mainColors(pixels([50, [0, 0, 0]], [50, [255, 255, 255]])));
    expect(toHsl(gray.accent).saturation).toBeLessThan(0.3);
  });
});
