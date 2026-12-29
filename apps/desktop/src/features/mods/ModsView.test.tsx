import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import type { FolderMod, ModSummary } from "../../types";
import { folderModKey, folderModsGame } from "../profiles/folderMods";
import type { ModProfiles } from "../profiles/useModProfiles";
import { ModsView } from "./ModsView";
import type { ModUpdates } from "./useModUpdates";

const nothing = () => undefined;
const own: FolderMod[] = [
  { folder: "Cloud", name: "Cloud (KH1)", author: null, description: "Playable in missions.", enabled: true },
  { folder: "HD PACK", name: "HD PACK", author: null, description: null, enabled: true },
];
const camera: ModSummary = { id: "camera", version: "1.0.0", name: "Free camera", authors: ["Someone"],
  path: "C:/camera.khmod", variants: [{ id: "kh1", games: ["kh1-final-mix"], editions: [], operationCount: 1 }] };

function page(selectedGame: string, focusedMod: string | null = null, mods = [camera], updates: Partial<ModUpdates> = {}) {
  return renderToStaticMarkup(<ModsView products={[]} melonMixGames={[]} folderMods={own}
    profiles={{ mods } as unknown as ModProfiles} locked={false}
    updates={{ outdated: [], updating: null, busy: false, update: () => Promise.resolve(), ...updates }} selectedGame={selectedGame}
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

describe("the mods with a newer version", () => {
  beforeEach(() => setLocalePreference("en"));
  const voices: ModSummary = { ...camera, id: "voices", name: "Voices", path: "C:/voices.khmod" };
  const both = [camera, voices];

  it("have a button, and there is another one for all of them", () => {
    expect(page("all", null, both)).not.toContain("Update");
    const one = page("all", null, both, { outdated: [voices] });
    expect(one.match(/>Update</g)).toHaveLength(1);
    expect(one).not.toContain("Update all");
    const all = page("all", null, both, { outdated: both });
    expect(all.match(/>Update</g)).toHaveLength(2);
    expect(all).toContain("Update all (2)");
  });

  it("wait for their turn, and only the one that is changing is blocked", () => {
    const html = page("all", null, both, { outdated: both, updating: voices, busy: true });
    const disabled = (row: string) => row.match(/<button[^>]*disabled=""/g)?.length ?? 0;
    const [heading, first, second] = html.split("<article");
    expect([heading, first, second].map((part) => disabled(part!))).toEqual([1, 1, 3]);
    expect(first).not.toContain("Updating…");
    expect(second).toContain("Updating…");
  });

  it("stay selected after the update", () => {
    const updated = { ...voices, version: "2.0.0" };
    expect(details(page("all", "voices@1.0.0", [camera, updated]))).toBe("Voices");
  });
});
