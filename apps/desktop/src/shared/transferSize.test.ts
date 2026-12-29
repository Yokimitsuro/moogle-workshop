import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../i18n";
import { transferSize } from "./transferSize";

describe("download size", () => {
  beforeEach(() => setLocalePreference("en"));
  it("shows megabytes received, and the total when it is known", () => {
    expect(transferSize(12_430_000, 80_524_149)).toBe("12.4 / 80.5 MB · 15%");
    expect(transferSize(12_430_000, null)).toBe("12.4 MB");
    expect(transferSize(12_430_000, 0)).toBe("12.4 MB");
    expect(transferSize(0)).toBe("0.0 MB");
  });
  it("drops decimals that do not matter in large downloads", () => {
    expect(transferSize(99_960_000, 691_000_000)).toBe("100 / 691 MB · 14%");
    expect(transferSize(1_250_000_000)).toBe("1,250 MB");
  });
  it("uses gigabytes for what is very large", () => {
    expect(transferSize(14_520_000_000, 45_400_000_000)).toBe("14.5 / 45.4 GB · 31%");
    expect(transferSize(0, 45_400_000_000)).toBe("0.0 / 45.4 GB · 0%");
  });
  it("shows only how far it is when the total is an estimate", () => {
    expect(transferSize(96_100_000, 192_200_000, true)).toBe("96.1 MB · 50%");
    expect(transferSize(96_100_000, null, true)).toBe("96.1 MB");
  });
  it("never exceeds the announced total", () => {
    expect(transferSize(9_000_000, 5_000_000)).toBe("5.0 / 5.0 MB · 100%");
  });
  it("uses the number format of the chosen language", () => {
    setLocalePreference("es");
    expect(transferSize(12_430_000, 80_524_149)).toBe("12,4 / 80,5 MB · 15%");
  });
});
