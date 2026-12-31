import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { OptionList } from "./OptionList";
import { changeOption, groupOptions, nameInGroup } from "./optionGroups";

const spanish = { id: "es", name: "In Spanish", group: "Opening" };
const ending = { id: "ending", name: "Ending", group: null };
const french = { id: "fr", name: "In French", group: "Opening" };
const options = [spanish, ending, french];

it("keeps the options of a group together", () => {
  expect(groupOptions(options)).toEqual([
    { group: "Opening", options: [spanish, french] },
    { group: null, options: [ending] },
  ]);
});

it("leaves only one option of each group, or none", () => {
  const first = changeOption(options, ["ending"], "es", true);
  expect(first).toEqual(["ending", "es"]);
  expect(changeOption(options, first, "fr", true)).toEqual(["ending", "fr"]);
  expect(changeOption(options, first, "es", false)).toEqual(["ending"]);
});

it("does not repeat the name of the group", () => {
  expect(nameInGroup({ id: "1", name: "Crown: Silver", group: "Crown" })).toBe("Silver");
  expect(nameInGroup(spanish)).toBe("In Spanish");
  expect(nameInGroup(ending)).toBe("Ending");
});

it("shows a group as one question, with the answer of none", () => {
  const html = renderToStaticMarkup(<OptionList options={options} isOn={(option) => option === french}
    disabled={false} detail={() => null} onChange={() => undefined} />);
  expect(html.match(/type="radio"/g)).toHaveLength(3);
  expect(html.match(/type="checkbox"/g)).toHaveLength(1);
  expect(html.match(/checked=""/g)).toHaveLength(1);
});
