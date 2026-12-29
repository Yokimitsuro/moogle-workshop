import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import type { FolderMod, ModSummary } from "../../types";
import { folderModKey, folderModsGame } from "../profiles/folderMods";
import type { ModProfiles } from "../profiles/useModProfiles";
import { ModsView } from "./ModsView";

const nothing = () => undefined;
const own: FolderMod[] = [
  { folder: "Cloud", name: "Cloud (KH1)", author: null, description: "Playable in missions.", enabled: true },
  { folder: "HD PACK", name: "HD PACK", author: null, description: null, enabled: true },
];
const camera: ModSummary = { id: "camera", version: "1.0.0", name: "Free camera", authors: ["Someone"],
  path: "C:/camera.khmod", variants: [{ id: "kh1", games: ["kh1-final-mix"], editions: [], operationCount: 1 }] };

function page(selectedGame: string, focusedMod: string | null = null, mods = [camera]) {
  return renderToStaticMarkup(<ModsView products={[]} melonMixGames={[]} folderMods={own}
    profiles={{ mods } as unknown as ModProfiles} locked={false} selectedGame={selectedGame}
    onSelectGame={nothing} focusedMod={focusedMod} onFocusMod={nothing} onAddMods={nothing}
    onOpenCatalog={nothing} onShowProfiles={nothing} />);
}
const rows = (html: string) => [...html.matchAll(/class="mod-title">([^<]+)</g)].map((match) => match[1]);
const details = (html: string) => /<aside.*?<h3>([^<]+)</.exec(html)?.[1];

describe("the mods that the player put in the game", () => {
  beforeEach(() => setLocalePreference("en"));

  it("are next to the mods of the library", () => {
    expect(rows(page("all"))).toEqual(["Free camera", "Cloud (KH1)", "HD PACK"]);
    expect(rows(page(folderModsGame))).toEqual(["Cloud (KH1)", "HD PACK"]);
    expect(rows(page("kh1-final-mix"))).toEqual(["Free camera"]);
    expect(rows(page("all", null, []))).toEqual(["Cloud (KH1)", "HD PACK"]);
    expect(page("kh2-final-mix")).toContain("empty-state");
  });

  it("show what their author wrote", () => {
    expect(details(page("all"))).toBe("Free camera");
    expect(details(page("all", folderModKey("HD PACK")))).toBe("HD PACK");
    const first = page(folderModsGame, "camera@1.0.0");
    expect(details(first)).toBe("Cloud (KH1)");
    expect(first).toContain("Playable in missions.");
    expect(first).not.toContain("remove-mod");
  });
});
