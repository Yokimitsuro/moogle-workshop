import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import { ModsFolderView } from "./ModsFolderPanel";

const nothing = () => undefined;
const view = (chosen: boolean, error: string | null = null) => renderToStaticMarkup(<ModsFolderView
  folder={{ folder: "D:\\Mods", chosen, size: 912_600_000 }} busy={false} moved={false} error={error}
  onOpen={nothing} onReset={nothing} onChange={nothing} />);

describe("the folder of the mods", () => {
  beforeEach(() => setLocalePreference("en"));

  it("shows where they are and how much they take", () => {
    expect(view(false)).toContain("D:\\Mods");
    expect(view(false)).toContain("913 MB");
  });

  it("offers the usual folder only when another one is in use", () => {
    expect(view(false)).not.toContain("Go back to the usual folder");
    expect(view(true)).toContain("Go back to the usual folder");
  });

  it("explains the problems", () => {
    expect(view(true, "There is not enough free space in this folder.")).toContain("There is not enough space in that folder.");
    expect(view(true, "The mods folder is missing: E:\\Mods")).toContain("cannot be found: E:\\Mods");
  });
});
