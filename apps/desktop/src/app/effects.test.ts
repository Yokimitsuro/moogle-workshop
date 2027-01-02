import { describe, expect, it } from "vitest";

const sources = import.meta.glob<string>("../**/*.{ts,tsx}", { query: "?raw", import: "default", eager: true });

describe("effects", () => {
  it("only return what cleans them up", () => {
    // React calls what an effect returns. In the newest browsers, scrollIntoView returns a promise,
    // and calling it left the whole window empty.
    const returned = Object.entries(sources).flatMap(([file, source]) =>
      [...source.matchAll(/Effect\(\(\) => (?!\{)(.*)/g)].map((match) => `${file}: ${match[1]}`));
    expect(returned).toEqual(["../features/sources/useModLinks.ts: followModLinks(setLinked), []);"]);
  });
});
