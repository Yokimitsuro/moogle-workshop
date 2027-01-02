import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  loadManualRoots,
  readManualRoots,
  restoreManualInstallations,
  saveManualRoot,
  withManualInstallation,
} from "./manualInstallations";
import type { DiscoveryResponse, ManualValidationResponse, PcProductId } from "../../types";

const steam = {
  store: "Steam", version: "Build 1", root: "C:\\Steam\\KH",
  validation: { state: "validated" as const, marker: null, issues: [] },
};

function detected(): DiscoveryResponse {
  return {
    detectedCount: 1,
    warnings: [],
    products: [
      { id: "kh-1.5-2.5", displayName: "1.5+2.5", games: ["kh1-final-mix"], installations: [steam] },
      { id: "kh-2.8", displayName: "2.8", games: [], installations: [] },
      { id: "kh3", displayName: "III", games: [], installations: [] },
    ],
  };
}

async function valid(productId: PcProductId, root: string): Promise<ManualValidationResponse> {
  return { productId, displayName: productId, root, validation: { state: "validated", marker: null, issues: [] } };
}

describe("remembered installation folders", () => {
  beforeEach(() => {
    const values = new Map<string, string>();
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => void values.set(key, value),
    });
  });
  afterEach(() => { vi.unstubAllGlobals(); });

  it("remembers one folder per collection until it is forgotten", () => {
    saveManualRoot("kh3", "D:\\First");
    saveManualRoot("kh3", "D:\\KH3");
    saveManualRoot("kh-2.8", "E:\\KH28");
    expect(loadManualRoots()).toEqual({ kh3: "D:\\KH3", "kh-2.8": "E:\\KH28" });
    saveManualRoot("kh3", null);
    expect(loadManualRoots()).toEqual({ "kh-2.8": "E:\\KH28" });
  });

  it("ignores malformed storage", () => {
    for (const raw of [null, "", "{", "[]", "null", "7"]) expect(readManualRoots(raw)).toEqual({});
    expect(readManualRoots(JSON.stringify({ kh3: 1, "kh-2.8": "", other: "C:\\x" }))).toEqual({});
  });

  it("restores saved folders next to the detected ones", async () => {
    const result = await restoreManualInstallations(
      detected(), { "kh-1.5-2.5": "D:\\KH", kh3: "D:\\KH3" }, valid);
    expect(result.products[0].installations.map((item) => item.store)).toEqual(["Steam", "Manual"]);
    expect(result.products[2].installations[0].root).toBe("D:\\KH3");
    expect(result.detectedCount).toBe(2);
  });

  it("does not repeat the folder that a store already has", () => {
    const root = steam.root.toUpperCase();
    expect(withManualInstallation(detected(), "kh-1.5-2.5", { root, validation: steam.validation })).toEqual(detected());
  });

  it("keeps an unavailable folder visible with its reason", async () => {
    const result = await restoreManualInstallations(detected(), { kh3: "D:\\Gone", "kh-2.8": "E:\\KH28" },
      (productId, root) => productId === "kh3" ? Promise.reject("missing root") : valid(productId, root));
    expect(result.products[2].installations[0]).toMatchObject({
      root: "D:\\Gone", validation: { state: "not-validated", issues: ["missing root"] },
    });
    expect(result.products[1].installations[0].validation.state).toBe("validated");
  });

  it("replaces or forgets only the manual entry", () => {
    const first = withManualInstallation(detected(), "kh-1.5-2.5", { root: "D:\\A", validation: steam.validation });
    const second = withManualInstallation(first, "kh-1.5-2.5", { root: "D:\\B", validation: steam.validation });
    expect(second.products[0].installations.map((item) => item.root)).toEqual(["C:\\Steam\\KH", "D:\\B"]);
    expect(withManualInstallation(second, "kh-1.5-2.5", null)).toEqual(detected());
  });
});
