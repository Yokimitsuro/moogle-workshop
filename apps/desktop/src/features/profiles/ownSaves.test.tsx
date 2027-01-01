import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import type { ProfileSummary } from "../../types";
import { SteamCloudPanel } from "../play/SteamCloudPanel";
import { DeleteProfile } from "./DeleteProfile";
import { OwnSaves } from "./OwnSaves";

const profile = (ownSaves?: boolean | null): ProfileSummary => ({
  id: "1", name: "Seed", productId: "kh-1.5-2.5", edition: "pc-hd-1.5-2.5", gameId: "kh2-final-mix", mods: [], ownSaves,
});
const nothing = () => undefined;
const choice = (ownSaves?: boolean | null) => renderToStaticMarkup(
  <OwnSaves profile={profile(ownSaves)} disabled={false} onChange={nothing} />,
);
const question = (ownSaves?: boolean | null) => renderToStaticMarkup(
  <DeleteProfile profile={profile(ownSaves)} disabled={false} onDelete={nothing} onCancel={nothing} />,
);

describe("the saves of a profile", () => {
  beforeEach(() => setLocalePreference("en"));

  it("are a choice only in the games where it is possible", () => {
    expect(choice()).toBe("");
    expect(choice(null)).toBe("");
    expect(choice(false)).not.toContain("checked");
    expect(choice(true)).toContain("checked");
  });
  it("say what happens with the ones of the player, when they are on", () => {
    expect(choice(true)).toContain("they come back by themselves");
    expect(choice(false)).not.toContain("they come back by themselves");
  });
  it("stay when the profile is deleted, unless the player says otherwise", () => {
    expect(question(true)).toContain("Also delete its saves");
    expect(question(true)).not.toContain("checked");
    expect(question(false)).not.toContain("Also delete its saves");
  });
  it("need the cloud of Steam off", () => {
    const html = renderToStaticMarkup(<SteamCloudPanel onOpen={nothing} />);
    expect(html).toContain("turn off Steam Cloud");
    expect(html.match(/<li>/g)).toHaveLength(3);
  });
  it("have errors that a player understands", () => {
    const file = "C:\\Users\\Ana\\KHIIFM_WW.png";
    expect(explainError(`the saves could not be changed in ${file}: Access is denied. (os error 5)`))
      .toBe(`The saves cannot be changed. Check that no other program is using this file and that your antivirus does not block it: ${file}`);
    expect(explainError("the saves of a profile are still in the game")).toContain("still open");
    expect(explainError("We could not find where the game keeps its saves. Play once")).toContain("Play once");
    expect(explainError("the save is a link to another file: C:\\a.png")).toContain("a link to another file");
    expect(explainError("the copy of your saves is not complete: C:\\saves")).toContain("C:\\saves");
  });
});
