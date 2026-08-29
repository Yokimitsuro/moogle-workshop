import { describe, expect, it } from "vitest";
import { classifyExternalUrl } from "./externalSources";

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
    ["https://mods.example/test.pak", "kh3-pak", "adapter-required"],
    ["https://mods.example/test.PAK", "kh3-pak", "adapter-required"],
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
