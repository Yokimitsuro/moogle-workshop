import { describe, expect, it } from "vitest";
import { classifyExternalUrl, gameHintForSource } from "./externalSources";

describe("source game hints", () => {
  it("does not guess a Git repository game from its name", () => {
    const source = classifyExternalUrl("https://codeberg.org/team/kh1-spanish");
    expect(gameHintForSource(source.kind)).toBeNull();
  });
  it("waits for the native package manifest", () => {
    expect(gameHintForSource("khmod")).toBeNull();
  });
  it("provides format hints for each legacy patch extension", () => {
    expect(gameHintForSource("kh1pcpatch")).toBe("kh1-final-mix");
    expect(gameHintForSource("kh2pcpatch")).toBe("kh2-final-mix");
    expect(gameHintForSource("compcpatch")).toBe("kh-re-chain-of-memories");
    expect(gameHintForSource("bbspcpatch")).toBe("kh-birth-by-sleep-final-mix");
    expect(gameHintForSource("dddpcpatch")).toBe("kh-dream-drop-distance-hd");
    expect(gameHintForSource("days")).toBe("kh-358-2-days-port");
    expect(gameHintForSource("recoded")).toBe("kh-recoded");
    expect(gameHintForSource("unreal-pak")).toBeNull();
  });
});
