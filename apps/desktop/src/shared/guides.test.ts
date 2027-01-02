import { expect, it } from "vitest";
import capability from "../../src-tauri/capabilities/default.json";
import { availableLocales, setLocalePreference } from "../i18n";
import { guideUrl, type Guide } from "./guides";

const all: Guide[] = ["modOptions", "tools", "saves"];

it("opens each guide in the language of the application", () => {
  setLocalePreference("es");
  expect(guideUrl("saves")).toBe("https://moogleworkshop.com/es/guias/editor-de-partidas-kingdom-hearts/");
  setLocalePreference("en");
  expect(guideUrl("modOptions", "large-files"))
    .toBe("https://moogleworkshop.com/guides/options-and-large-files-in-mods/#large-files");
  for (const locale of availableLocales.filter((one) => one !== "en")) {
    setLocalePreference(locale);
    for (const guide of all) expect(guideUrl(guide)).toContain(`moogleworkshop.com/${locale}/`);
  }
});

it("may open the guides in the browser", () => {
  const allowed = capability.permissions.flatMap((permission) =>
    typeof permission === "object" && permission.identifier === "opener:allow-open-url" ? permission.allow : []);
  const starts = allowed.map(({ url }) => url.replace("*", ""));
  for (const guide of all) expect(starts.some((start) => guideUrl(guide).startsWith(start)), guide).toBe(true);
});
