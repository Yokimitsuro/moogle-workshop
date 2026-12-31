import { renderToStaticMarkup } from "react-dom/server";
import { beforeAll, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import { NeededModsDialog } from "./NeededModsDialog";

const other = { name: "author/shared-rooms", url: "https://github.com/author/shared-rooms", isInstalled: false };
const more = { name: "author/voices", url: "https://github.com/author/voices", isInstalled: false };
const ask = (mods: (typeof other)[]) => renderToStaticMarkup(
  <NeededModsDialog question={{ title: "More rooms", mods, answer: () => undefined }} />,
);

beforeAll(() => setLocalePreference("en"));

it("asks for the other mod with its name and its page", () => {
  const html = ask([other]);
  expect(html).toContain("More rooms does not work without this mod.");
  expect(html).toContain('href="https://github.com/author/shared-rooms"');
  expect(html).toContain("shared rooms");
  expect(html).toContain("Add both");
});

it("asks once for several mods", () => {
  const html = ask([other, more]);
  expect(html.match(/<li>/g)).toHaveLength(2);
  expect(html).toContain("Add all");
});
