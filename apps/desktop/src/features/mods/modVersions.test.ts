import { beforeEach, describe, expect, it } from "vitest";
import { setLocalePreference } from "../../i18n";
import type { ModSummary } from "../../types";
import { updateEach } from "./modVersions";

const mod = (id: string, version: string): ModSummary =>
  ({ id, version, name: id.toUpperCase(), authors: [], path: `C:/${id}.khmod`, variants: [] });
const old = [mod("a", "1"), mod("b", "1"), mod("c", "1")];

/** A library where each update brings the version 2 of a mod, and of the ones that it needs. */
function library(answer: (id: string) => string[] | Error) {
  let mods = old;
  const asked: string[] = [];
  const update = async (outdated: ModSummary) => {
    asked.push(outdated.id);
    const updated = answer(outdated.id);
    if (updated instanceof Error) throw updated;
    mods = mods.map((item) => updated.includes(item.id) ? mod(item.id, "2") : item);
    return { mods, profiles: { activeProfile: null, profiles: [] } };
  };
  return { asked, update };
}

describe("updating several mods", () => {
  beforeEach(() => setLocalePreference("en"));

  it("does not ask twice for a mod that came with another one", async () => {
    const { asked, update } = library((id) => id === "a" ? ["a", "b"] : [id]);
    expect(await updateEach(old, update)).toEqual([]);
    expect(asked).toEqual(["a", "c"]);
  });

  it("continues after a mod that fails and says which one it was", async () => {
    const { asked, update } = library((id) => id === "b" ? new Error("Broken recipe") : [id]);
    expect(await updateEach(old, update)).toEqual(["B could not be updated: Broken recipe"]);
    expect(asked).toEqual(["a", "b", "c"]);
  });

  it("stops when the player cancels", async () => {
    const { asked, update } = library((id) => id === "b" ? new Error("operation_cancelled") : [id]);
    expect(await updateEach(old, update)).toEqual([]);
    expect(asked).toEqual(["a", "b"]);
  });
});
