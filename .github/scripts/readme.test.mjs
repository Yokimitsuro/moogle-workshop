import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import test from "node:test";

const main = new URL("../../README.md", import.meta.url);
const folder = new URL("../../docs/readme/", import.meta.url);
const translations = readdirSync(folder).map((name) => new URL(name, folder));

const read = (file) => readFileSync(file, "utf8").replaceAll("\r\n", "\n");
const all = (text, pattern) => [...text.matchAll(pattern)].map((match) => match[1] ?? match[0]);
const links = (text) => all(text, /\]\(([^)]+)\)/g);
const isPage = (link) => !/^(https?:|#)/.test(link);
/** How GitHub names the place of a heading. */
const place = (heading) =>
  heading.toLowerCase().replace(/[^\p{L}\p{M}\p{N}\p{Pc} -]/gu, "").replaceAll(" ", "-");

/** What must be the same in every language. */
function outline(file) {
  const text = read(file);
  return {
    headings: all(text, /^(#+) /gm),
    links: links(text).filter((link) => !link.startsWith("#") && !link.includes("README"))
      .map((link) => (isPage(link) ? new URL(link, file).href : link)).sort(),
    rows: all(text, /^\|/gm).length,
    points: all(text, /^(- |\d\. )/gm),
    code: all(text, /```[^]*?```/g),
  };
}

test("there is a README for each language of the application", () => {
  const locales = readdirSync(new URL("../../apps/desktop/src/i18n/locales/", import.meta.url));
  const expected = ["es.ts", ...locales.filter((name) => name !== "en.ts")];
  assert.deepEqual(
    translations.map((file) => file.pathname.split("README.")[1]).sort(),
    expected.map((name) => name.replace(".ts", ".md")).sort(),
  );
});

const pagesIn = (path) => {
  const place = new URL(path, import.meta.url);
  return readdirSync(place).filter((name) => name.endsWith(".md")).map((name) => new URL(name, place));
};

for (const file of [...pagesIn("../../"), ...pagesIn("../../docs/"), ...translations]) {
  test(`${file.pathname.split("/").slice(-2).join("/")} has no broken links`, () => {
    for (const link of links(read(file))) {
      if (!isPage(link) && !link.startsWith("#")) continue;
      const target = new URL(link, file);
      assert.ok(existsSync(target), link);
      if (!target.hash) continue;
      const places = all(read(target), /^#+ (.+)$/gm).map(place);
      assert.ok(places.includes(decodeURIComponent(target.hash.slice(1))), link);
    }
  });
}

for (const file of translations) {
  test(`${file.pathname.split("/").at(-1)} says the same as the English one`, () => {
    assert.deepEqual(outline(file), outline(main));
  });
}
