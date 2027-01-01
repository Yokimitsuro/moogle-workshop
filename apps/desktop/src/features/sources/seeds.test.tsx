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

it("says that the profile of a seed has its own saves", () => {
  const html = renderToStaticMarkup(<SeedProfile name="Ana" disabled={false} onRename={() => undefined} />);
  expect(html).toContain('value="Ana"');
  expect(html).toContain(t("Cada seed tiene su propio perfil, con los mods que necesita ya en orden y sus propias partidas."));
});
