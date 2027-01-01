import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { seedName } from "./seedName";
import { SeedProfile } from "./SeedProfile";

it("gives each seed a name of its own", () => {
  expect(seedName("Ana", [])).toBe("Seed de Ana");
  expect(seedName("Ana", ["Seed de Ana", "Seed de Ana 2", "KH2"])).toBe("Seed de Ana 3");
  expect(seedName("", [])).toBe("Seed");
});

it("warns about the slot that the mods of KH2 use", () => {
  const profile = (game: string) => renderToStaticMarkup(
    <SeedProfile game={game} name="Ana" disabled={false} onRename={() => undefined} />,
  );
  expect(profile("kh2-final-mix")).toContain("ranura 99");
  expect(profile("kh1-final-mix")).not.toContain("ranura 99");
});
