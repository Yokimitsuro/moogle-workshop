import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import { createArtworkLoader } from "./themeArt";
import { themeIds } from "./themes";

const picture = "data:image/jpeg;base64,AAAA";

describe("theme artwork", () => {
  it("has a source for every theme", () => {
    const catalog = readFileSync(new URL("../../../../../crates/theme-art/src/catalog.rs", import.meta.url), "utf8");
    const sources = [...catalog.matchAll(/theme: "([^"]+)"/g)].map((match) => match[1]);
    expect(sources.sort()).toEqual([...themeIds].sort());
  });

  it("asks again only for missing or replaceable pictures", async () => {
    const load = vi.fn(async (theme: string, installations: string[] | null) => {
      if (theme === "kh1") return { url: picture, replaceable: false };
      if (theme === "days") return { url: picture, replaceable: installations === null };
      return null;
    });
    const display = vi.fn();
    const loadArtwork = createArtworkLoader(load, display);
    await loadArtwork(null);
    expect(load).toHaveBeenCalledTimes(themeIds.length);
    expect(display.mock.calls.map(([theme]) => theme).sort()).toEqual(["days", "kh1"]);

    load.mockClear();
    await loadArtwork(["C:/Games"]);
    expect(load.mock.calls.map(([theme]) => theme)).not.toContain("kh1");
    expect(load).toHaveBeenCalledWith("days", ["C:/Games"]);

    load.mockClear();
    await loadArtwork(["C:/Games"]);
    expect(load.mock.calls.map(([theme]) => theme)).not.toContain("days");
  });

  it("continues after a failure and rejects anything but a local picture", async () => {
    const display = vi.fn();
    await createArtworkLoader(async (theme) => {
      if (theme === "kh1") throw new Error("offline");
      if (theme === "kh2") return { url: picture, replaceable: false };
      return { url: 'https://example.com/a.png") red', replaceable: false };
    }, display)(null);
    expect(display.mock.calls).toEqual([["kh2", `url("${picture}")`]]);
  });
});
