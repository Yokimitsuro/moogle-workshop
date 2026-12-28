import { afterEach, beforeEach, expect, test, vi } from "vitest";

const steps: string[] = [];
const invoke = vi.fn<(command: string) => Promise<void>>();

vi.mock("@tauri-apps/api/core", () => ({ invoke: (command: string) => invoke(command) }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: async () => void steps.push("open again") }));
vi.mock("@tauri-apps/plugin-updater", () => ({
  check: async () => ({
    currentVersion: "0.1.1",
    version: "0.1.2",
    download: async () => void steps.push("download"),
    install: async () => void steps.push("install"),
    close: async () => undefined,
  }),
}));

const { checkForClientUpdate, installClientUpdate } = await import("./updates");
const busy = "Wait until the game is ready before updating.";

beforeEach(async () => {
  vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
  steps.length = 0;
  invoke.mockReset().mockResolvedValue(undefined);
  await checkForClientUpdate();
});

afterEach(() => vi.unstubAllGlobals());

test("an update is downloaded, installed and opened", async () => {
  await installClientUpdate(() => undefined);
  expect(steps).toEqual(["download", "install", "open again"]);
});

test("nothing is downloaded while a game is being prepared", async () => {
  invoke.mockRejectedValue(busy);
  await expect(installClientUpdate(() => undefined)).rejects.toBe(busy);
  expect(steps).toEqual([]);
});

test("a game started during the download delays the update, without downloading again", async () => {
  invoke.mockResolvedValueOnce(undefined).mockRejectedValueOnce(busy);
  await expect(installClientUpdate(() => undefined)).rejects.toBe(busy);
  expect(steps).toEqual(["download"]);

  await installClientUpdate(() => undefined);
  expect(steps).toEqual(["download", "install", "open again"]);
});
