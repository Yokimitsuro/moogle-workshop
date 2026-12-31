import { describe, expect, it } from "vitest";
import { parseActiveView } from "./navigation";

describe("view navigation", () => {
  it.each(["library", "catalog", "source", "create", "tools", "saves", "mods", "profiles", "settings"])(
    "accepts the independent %s view",
    (view) => expect(parseActiveView(view)).toBe(view),
  );

  it("returns to the library for missing or unknown views", () => {
    expect(parseActiveView(null)).toBe("library");
    expect(parseActiveView("installations")).toBe("library");
  });
});
