import { describe, expect, it } from "vitest";
import { classifyExternalUrl, gitHubRepository } from "./externalSources";

describe("classifyExternalUrl", () => {
  it("normalizes GitHub owner/repository shorthand", () => {
    expect(classifyExternalUrl("Truthkey/BBSUM_Mod")).toMatchObject({
      normalizedUrl: "https://github.com/Truthkey/BBSUM_Mod",
      kind: "git-repository",
      readiness: "translator-required",
    });
  });

  it.each([
    "https://gitlab.example/group/project.git",
    "https://codeberg.org/author/project",
    "https://git.example/team/nested/project",
  ])("accepts HTTPS Git repository %s", (url) => {
    expect(classifyExternalUrl(url)).toMatchObject({
      kind: "git-repository",
      readiness: "translator-required",
    });
  });

  it.each([
    ["https://mods.example/test.khmod", "khmod", "ready"],
    ["https://mods.example/test.pak", "unreal-pak", "ready"],
    ["https://mods.example/test.PAK", "unreal-pak", "ready"],
    ["https://mods.example/test.kh1pcpatch", "kh1pcpatch", "translator-required"],
    ["https://mods.example/test.kh2pcpatch", "kh2pcpatch", "translator-required"],
    ["https://mods.example/test.compcpatch", "compcpatch", "translator-required"],
    ["https://mods.example/test.bbspcpatch", "bbspcpatch", "translator-required"],
    ["https://mods.example/test.dddpcpatch", "dddpcpatch", "translator-required"],
    ["https://mods.example/test.days", "days", "translator-required"],
    ["https://mods.example/test.recoded", "recoded", "translator-required"],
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

describe("the mods of GitHub", () => {
  it("are known by their address or by their name", () => {
    for (const text of ["aqua/rooms", " https://github.com/aqua/rooms/ ", "https://github.com/aqua/rooms.git"]) {
      expect(gitHubRepository(text), text).toBe("aqua/rooms");
    }
    for (const text of ["", "aqua", "https://example.com/a/b", "https://github.com/a/b/releases", "http://github.com/a/b"]) {
      expect(gitHubRepository(text), text).toBeNull();
    }
  });
});
