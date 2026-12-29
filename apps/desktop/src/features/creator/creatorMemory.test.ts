import { describe, expect, it } from "vitest";
import { readMemory } from "./creatorMemory";

describe("what the page to create mods remembers", () => {
  it("reads the author and the folders", () => {
    const memory = { author: "Ana", folders: { "kh2-final-mix": "D:\\KH2" } };
    expect(readMemory(JSON.stringify(memory))).toEqual(memory);
  });

  it("ignores what is damaged", () => {
    const empty = { author: "", folders: {} };
    for (const raw of [null, "{", "null", "[]", '{"author":3,"folders":{"kh3-remind":7,"kh-coded":""}}']) {
      expect(readMemory(raw)).toEqual(empty);
    }
  });
});
