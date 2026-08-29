import { describe, expect, it } from "vitest";
import { classifyExternalUrl, parseOpenKhFeed } from "./externalSources";

describe("parseOpenKhFeed", () => {
  it("merges duplicate repositories across games", () => {
    const result = parseOpenKhFeed({
      mods: {
        kh1: [{ repo: "Example/MultiGame" }],
        kh2: [{ repo: "example/multigame" }, { repo: "Author/KH2-Mod" }],
      },
    });

    expect(result).toHaveLength(2);
    expect(result.find((mod) => mod.name === "MultiGame")?.games).toEqual([
      "kh1",
      "kh2",
    ]);
  });

  it("ignores malformed entries and unknown game groups", () => {
    expect(
      parseOpenKhFeed({
        mods: {
          kh1: [{ repo: "../escape" }, {}, { repo: "Valid/Repo" }],
          future: [{ repo: "Future/Repo" }],
        },
      }),
    ).toEqual([
      {
        repo: "Valid/Repo",
        name: "Repo",
        author: "Valid",
        sourceUrl: "https://github.com/Valid/Repo",
        games: ["kh1"],
      },
    ]);
  });

  it("rejects an unexpected root shape", () => {
    expect(() => parseOpenKhFeed([])).toThrow("estructura esperada");
  });
});

describe("classifyExternalUrl", () => {
  it("normalizes OpenKH-style GitHub shorthand", () => {
    expect(classifyExternalUrl("Truthkey/BBSUM_Mod")).toMatchObject({
      normalizedUrl: "https://github.com/Truthkey/BBSUM_Mod",
      kind: "github-repository",
      readiness: "translator-required",
    });
  });

  it.each([
    ["https://mods.example/test.khmod", "khmod", "ready"],
    ["https://mods.example/test.kh1pcpatch", "kh1pcpatch", "adapter-required"],
    ["https://mods.example/test.kh2pcpatch", "kh2pcpatch", "adapter-required"],
    ["https://mods.example/test.compcpatch", "compcpatch", "adapter-required"],
    ["https://mods.example/test.bbspcpatch", "bbspcpatch", "adapter-required"],
    ["https://mods.example/test.dddpcpatch", "dddpcpatch", "adapter-required"],
  ])("classifies %s", (url, kind, readiness) => {
    expect(classifyExternalUrl(url)).toMatchObject({ kind, readiness });
  });

  it.each([
    "http://mods.example/test.khmod",
    "https://localhost/test.khmod",
    "https://127.0.0.1/test.khmod",
    "https://user:pass@mods.example/test.khmod",
    "https://mods.example/test.zip",
  ])("rejects unsafe or unsupported URL %s", (url) => {
    expect(() => classifyExternalUrl(url)).toThrow();
  });
});
