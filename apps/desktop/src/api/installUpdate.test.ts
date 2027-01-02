import { afterEach, beforeEach, expect, test, vi } from "vitest";

const steps: string[] = [];
let offline = false;
const invoke = vi.fn<(command: string) => Promise<void>>();

vi.mock("@tauri-apps/api/app", () => ({ getVersion: async () => "0.1.1" }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: (command: string) => invoke(command) }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: async () => void steps.push("open again") }));
vi.mock("@tauri-apps/plugin-updater", () => ({
  check: async () => {
    if (offline) throw new Error("offline");
    return {
      currentVersion: "0.1.1",
      version: "0.1.2",
      download: async () => void steps.push("download"),
      install: async () => void steps.push("install"),
      close: async () => undefined,
    };
  },
}));

const { checkForClientUpdate, installClientUpdate, updatesAreOff } = await import("./clientUpdate");
const busy = "Wait until the work in progress ends before updating.";

beforeEach(async () => {
  vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
  steps.length = 0;
  offline = false;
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

test("a check without internet keeps the version that was found before", async () => {
  offline = true;
  await expect(checkForClientUpdate()).rejects.toThrow("offline");
  await installClientUpdate(() => undefined);
  expect(steps).toEqual(["download", "install", "open again"]);
});

test("a copy that was not published cannot look for updates", () => {
  expect(updatesAreOff("Updater does not have any endpoints set.")).toBe(true);
  expect(updatesAreOff(new Error("offline"))).toBe(false);
});
