import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { OptionChoice } from "./OptionChoice";
import { chosenSize, suggestedOptions } from "./sourceOptions";

const opening = { id: "download-1", name: "Opening", size: 400_000_000, group: null, isOn: false };
const ending = { id: "download-2", name: "Ending", size: 600_000_000, group: null, isOn: true };
const crown = { id: "preference-001-silver", name: "Crown: Silver", size: 0, group: null, isOn: false };
const review = { options: [opening, ending, crown], downloadSize: 1_500_000_000 };

it("marks the parts that the player already uses", () => {
  expect(suggestedOptions(review)).toEqual([ending.id]);
});

it("marks only one part of each group", () => {
  const songs = [opening, ending].map((song) => ({ ...song, group: "Song", isOn: true }));
  expect(suggestedOptions({ options: [...songs, crown], downloadSize: 0 })).toEqual([ending.id]);
});

it("only counts what will be downloaded", () => {
  expect(chosenSize(review, [])).toBe(500_000_000);
  expect(chosenSize(review, [opening.id, crown.id])).toBe(900_000_000);
  expect(chosenSize(review, [opening.id, ending.id])).toBe(1_500_000_000);
});

it("shows the size of the parts that are downloaded", () => {
  const html = renderToStaticMarkup(
    <OptionChoice options={review.options} chosen={[ending.id]} disabled={false} onChoose={() => undefined} />,
  );
  expect(html.match(/type="checkbox"/g)).toHaveLength(3);
  expect(html.match(/checked=""/g)).toHaveLength(1);
  expect(html.match(/<small>/g)).toHaveLength(2);
});
