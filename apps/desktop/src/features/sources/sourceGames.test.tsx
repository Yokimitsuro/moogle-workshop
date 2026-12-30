import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import { GameChoice } from "./GameChoice";
import { gameQuestion, mustChooseGame, suggestedGames, toggleGame } from "./sourceGames";

const pc = "kh-358-2-days-port";
const ds = "kh-358-2-days";
const review = { detectedGame: null, otherGames: [], isCollection: false, importableGames: [] };
const plain = { ...review, detectedGame: "kh2-final-mix" };
const days = { ...review, detectedGame: pc, otherGames: [ds] };
const collection = { ...review, isCollection: true, importableGames: ["kh1-final-mix", "kh2-final-mix"] };
const has = (...games: string[]) => (game: string) => games.includes(game);

describe("the game of a mod", () => {
  it("is not asked when the mod says it", () => {
    expect(gameQuestion(plain)).toBeNull();
    expect(mustChooseGame(plain, has())).toBe(false);
    expect(suggestedGames(plain, has())).toEqual(["kh2-final-mix"]);
  });
  it("is asked when the mod does not say it, and it is only one", () => {
    expect(gameQuestion(review)).toEqual({ options: null, several: false });
    expect(mustChooseGame(review, has(pc))).toBe(true);
    expect(suggestedGames(review, has(pc))).toEqual([]);
    expect(suggestedGames(review, has(), ["kh1-final-mix"])).toEqual(["kh1-final-mix"]);
    expect(suggestedGames(review, has(), ["kh1-final-mix", "kh3-remind"])).toEqual([]);
    expect(toggleGame(["kh1-final-mix"], "kh3-remind", false)).toEqual(["kh3-remind"]);
  });
  it("can be several when the mod works in all of them", () => {
    expect(gameQuestion(days)).toEqual({ options: [pc, ds], several: true });
    expect(suggestedGames(days, has(pc, ds))).toEqual([pc, ds]);
    expect(suggestedGames(days, has(ds))).toEqual([ds]);
    expect(suggestedGames(days, has())).toEqual([pc]);
    expect(toggleGame([pc, ds], pc, true)).toEqual([ds]);
    expect(toggleGame([ds], pc, true)).toEqual([ds, pc]);
  });
  it("does not stop a link of 358/2 Days when the player has only one version", () => {
    expect(mustChooseGame(days, has(ds))).toBe(false);
    expect(mustChooseGame(days, has(pc, ds))).toBe(true);
    expect(mustChooseGame(days, has())).toBe(true);
  });
  it("is always asked in a collection", () => {
    expect(mustChooseGame(collection, has("kh1-final-mix"))).toBe(true);
    expect(suggestedGames(collection, has("kh1-final-mix"))).toEqual(["kh1-final-mix"]);
    expect(suggestedGames(collection, has())).toEqual([]);
  });
  it("tells the two versions of 358/2 Days apart", () => {
    setLocalePreference("es");
    const html = renderToStaticMarkup(
      <GameChoice games={[pc, ds]} several chosen={[ds]} disabled={false} onChoose={() => undefined} />);
    expect(html).toContain("358/2 Days de PC");
    expect(html).toContain("Elegido por ti: 358/2 Days de Nintendo DS");
    expect(html.match(/aria-pressed="true"/g)).toHaveLength(1);
  });
});
