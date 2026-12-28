import { describe, expect, it } from "vitest";
import { libraryGames, parseActiveView } from "./navigation";
import type { ProductSlot } from "./types";

describe("view navigation", () => {
  it.each(["library", "catalog", "source", "mods", "profiles", "settings"])(
    "accepts the independent %s view",
    (view) => expect(parseActiveView(view)).toBe(view),
  );

  it("returns to the library for missing or unknown views", () => {
    expect(parseActiveView(null)).toBe("library");
    expect(parseActiveView("installations")).toBe("library");
  });
});

describe("library collection navigation", () => {
  const products: ProductSlot[] = [
    { id: "kh-1.5-2.5", displayName: "1.5+2.5", games: ["kh1", "recom", "kh2", "bbs"], installations: [] },
    { id: "kh-2.8", displayName: "2.8", games: ["ddd", "0.2"], installations: [] },
    { id: "kh3", displayName: "III", games: ["kh3"], installations: [] },
  ];

  it.each(products)("shows only the games in $displayName, even before installation", (product) => {
    const games = libraryGames(products, product.id);
    expect(games.map((game) => game.gameId)).toEqual(product.games);
    expect(games.every((game) => game.product.id === product.id)).toBe(true);
    expect(games.every((game) => game.index === products.indexOf(product))).toBe(true);
  });

  it("restores all seven games when the collection filter is cleared", () => {
    expect(libraryGames(products, "all").map((game) => game.gameId))
      .toEqual(products.flatMap((product) => product.games));
  });

  it("handles discovery still loading without errors", () => {
    expect(libraryGames([], "kh-2.8")).toEqual([]);
  });
});
