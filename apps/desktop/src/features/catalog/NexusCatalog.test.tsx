import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { setLocalePreference } from "../../i18n";
import { gameLabels } from "../../shared/gameLabels";
import { NexusCatalog, nexusGames } from "./NexusCatalog";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const page = (query: string) => renderToStaticMarkup(
  <NexusCatalog query={query} onQuery={() => undefined} onOpen={() => undefined} onAddFile={() => undefined} />);

describe("Nexus Mods", () => {
  beforeEach(() => setLocalePreference("en"));
  it("has one button for each game that the native side can open", () => {
    const native = readFileSync(new URL("../../../src-tauri/src/catalog/nexus.rs", import.meta.url), "utf8");
    for (const game of nexusGames) {
      expect(native).toContain(`"${game}"`);
      expect(page("")).toContain(gameLabels[game]);
    }
    expect(native).toContain(`const GAMES: [(&str, &str); ${nexusGames.length}]`);
    expect(page("").match(/See its mods/g)).toHaveLength(nexusGames.length);
  });
  it("takes the text that the player wrote", () => {
    expect(page("  ")).toContain("See its mods");
    expect(page(" sora ").match(/Search “sora”/g)).toHaveLength(nexusGames.length);
  });
});
