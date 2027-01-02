import { renderToStaticMarkup } from "react-dom/server";
import { createElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setLocalePreference } from "../../i18n";
import { GameCover } from "./GameCover";
import { readGamePictures, setGamePicture } from "./gamePictures";

const picture = "data:image/jpeg;base64,AAAA";
const cover = (gameId: string) => renderToStaticMarkup(createElement(GameCover, { gameId, name: "The game", label: "KH" }));

describe("the pictures of the games", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    setGamePicture("kh3-remind", null);
  });

  it("only reads pictures, and only of the games that there are", () => {
    const saved: Record<string, string> = {
      "moogle-workshop.game-picture.kh3-remind": picture,
      "moogle-workshop.game-picture.kh1-final-mix": "https://example.com/picture.jpg",
      "moogle-workshop.game-picture.other": picture,
    };
    expect(readGamePictures((key) => saved[key] ?? null)).toEqual({ "kh3-remind": picture });
  });

  it("shows the one of the player until they bring back the original", () => {
    setLocalePreference("en");
    expect(cover("kh3-remind")).toContain("Change the picture of The game");
    expect(cover("kh3-remind")).not.toContain("original picture");
    expect(setGamePicture("kh3-remind", picture)).toBe(true);
    expect(cover("kh3-remind")).toContain(picture);
    expect(cover("kh3-remind")).toContain("Bring back the original picture of The game");
    expect(cover("kh1-final-mix")).not.toContain(picture);
    setGamePicture("kh3-remind", null);
    expect(cover("kh3-remind")).not.toContain(picture);
  });

  it("keeps the one that there was when the new one does not fit", () => {
    setGamePicture("kh3-remind", picture);
    vi.stubGlobal("localStorage", { setItem: () => { throw new Error("QuotaExceededError"); } });
    expect(setGamePicture("kh3-remind", "data:image/jpeg;base64,BBBB")).toBe(false);
    expect(cover("kh3-remind")).toContain(picture);
  });
});
