import { renderToStaticMarkup } from "react-dom/server";
import { beforeAll, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import { allNews, unseenNews } from "./news";
import { NewsDialog } from "./NewsDialog";

const news = [3, 2, 1].map((id) => ({ id, changes: () => ["Change " + id] }));
const ids = (seen: string | null, isNewPlayer = false) => unseenNews(seen, isNewPlayer, news).map(({ id }) => id);

beforeAll(() => setLocalePreference("en"));

it("shows only what came after the last visit", () => {
  expect(ids("3")).toEqual([]);
  expect(ids("1")).toEqual([3, 2]);
  expect(ids("4")).toEqual([]);
  expect(ids("bad")).toEqual([]);
});

it("does not call it news when the application is new", () => {
  expect(ids(null, true)).toEqual([]);
  // The versions before this window did not save anything about it.
  expect(ids(null)).toEqual([3, 2, 1]);
});

it("has the newest first, with something to say", () => {
  const numbers = allNews.map(({ id }) => id);
  expect(numbers).toEqual(numbers.map((_, index) => numbers.length - index));
  for (const { changes } of allNews) expect(changes().length).toBeGreaterThan(0);
});

it("wishes a happy new year only in January", () => {
  const html = (today: string) => renderToStaticMarkup(
    <NewsDialog version="0.1.50" news={news} onClose={() => undefined} today={new Date(today)} />,
  );
  expect(html("2027-01-01T00:00")).toContain("Happy New Year!");
  expect(html("2027-02-01T00:00")).not.toContain("Happy New Year!");
});

it("lists the changes with the version", () => {
  const html = renderToStaticMarkup(<NewsDialog version="0.1.50" news={news} onClose={() => undefined} />);
  expect(html).toContain("Moogle Workshop 0.1.50");
  expect(html.match(/<li>/g)).toHaveLength(3);
});
