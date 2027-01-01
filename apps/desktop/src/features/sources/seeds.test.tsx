import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { t } from "../../i18n";
import { seedName } from "./seedName";
import { SeedProfile } from "./SeedProfile";

it("gives each seed a name of its own", () => {
  const first = t("Seed de {player}", { player: "Ana" });
  expect(seedName("Ana", [])).toBe(first);
  expect(seedName("Ana", [first, `${first} 2`, "KH2"])).toBe(`${first} 3`);
  expect(seedName("", [])).toBe("Seed");
});

it("warns about the slot that the mods of KH2 use", () => {
  const profile = (game: string) => renderToStaticMarkup(
    <SeedProfile game={game} name="Ana" disabled={false} onRename={() => undefined} />,
  );
  expect(profile("kh2-final-mix")).toContain("99");
  expect(profile("kh1-final-mix")).not.toContain("99");
});
