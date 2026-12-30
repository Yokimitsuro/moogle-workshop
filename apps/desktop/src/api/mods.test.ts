import { expect, test, vi } from "vitest";
import { classifyExternalUrl } from "../features/sources/externalSources";

const open = vi.fn<(options: { filters: { extensions: string[] }[] }) => Promise<string | null>>();
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open }));

test("every file that a link can bring can also be chosen in this computer", async () => {
  vi.stubGlobal("window", { __TAURI_INTERNALS__: {}, addEventListener: () => undefined });
  open.mockResolvedValue(null);
  const { chooseModPackage } = await import("./mods");
  await chooseModPackage();
  vi.unstubAllGlobals();

  const extensions = open.mock.calls[0]![0].filters[0]!.extensions;
  expect(extensions).toContain("recoded");
  // A ZIP can hold anything, so it is only accepted from this computer.
  for (const extension of extensions.filter((extension) => extension !== "zip")) {
    expect(classifyExternalUrl(`https://mods.example/mod.${extension}`).kind).toBeTruthy();
  }
});
