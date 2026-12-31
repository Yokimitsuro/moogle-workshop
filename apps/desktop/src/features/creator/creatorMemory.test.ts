import { describe, expect, it } from "vitest";
import { readMemory } from "./creatorMemory";

describe("what the page to create mods remembers", () => {
  it("reads the author, the folders and what was chosen for each one", () => {
    const memory = {
      author: "Ana", folders: { "kh2-final-mix": "D:\\KH2" },
      choices: { "kh2-final-mix": { groups: { Blue: "Color" }, needs: ["a/b"] } },
    };
    expect(readMemory(JSON.stringify(memory))).toEqual(memory);
  });

  it("ignores what is damaged", () => {
    const empty = { author: "", folders: {}, choices: {} };
    for (const raw of [null, "{", "null", "[]", '{"author":3,"folders":{"kh3-remind":7,"kh-coded":""}}']) {
      expect(readMemory(raw)).toEqual(empty);
    }
    const damaged = { choices: { a: {}, b: { groups: { Blue: 3, Red: "" }, needs: "x" }, c: { groups: null, needs: [1, "a/b"] } } };
    const nothing = { groups: {}, needs: [] };
    expect(readMemory(JSON.stringify(damaged)).choices).toEqual({ a: nothing, b: nothing, c: { groups: {}, needs: ["a/b"] } });
  });
});
