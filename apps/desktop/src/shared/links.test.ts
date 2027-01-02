import { expect, it } from "vitest";
import capability from "../../src-tauri/capabilities/default.json";
import { MODS_GUIDE, SAVES_GUIDE, TOOLS_GUIDE } from "./branding";

it("may open the guides in the browser", () => {
  const allowed = capability.permissions.flatMap((permission) =>
    typeof permission === "object" && permission.identifier === "opener:allow-open-url" ? permission.allow : []);
  const starts = allowed.map(({ url }) => url.replace("*", ""));
  for (const guide of [MODS_GUIDE, TOOLS_GUIDE, SAVES_GUIDE]) {
    expect(starts.some((start) => guide.startsWith(start)), guide).toBe(true);
  }
});
