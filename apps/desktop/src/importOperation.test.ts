import { describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { invokeImport, isImportCancelled, operationPercent } from "./importOperation";
import type { ImportProgress } from "./importOperation";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const progress: ImportProgress = {
  operationId: "current", stage: "verifying", completed: 2, total: 8, cancellable: true,
};

describe("import operation progress", () => {
  it("uses measured stage progress and an indeterminate bar for unknown totals", () => {
    expect(operationPercent(progress)).toBe(25);
    expect(operationPercent({ ...progress, total: null })).toBeUndefined();
    expect(operationPercent({ ...progress, total: 0 })).toBeUndefined();
    expect(operationPercent({ ...progress, completed: 20 })).toBe(100);
  });
  it("recognizes cancellation without hiding real errors", () => {
    expect(isImportCancelled("operation_cancelled")).toBe(true);
    expect(isImportCancelled(new Error("operation_cancelled"))).toBe(true);
    expect(isImportCancelled("HTTP 401")).toBe(false);
  });
  it("registers before invoking, filters stale progress and releases listeners on failure", async () => {
    const dispose = vi.fn();
    const onProgress = vi.fn();
    vi.mocked(listen).mockImplementation(async (_event, handler) => {
      handler({ event: "mod-operation-progress", id: 1, payload: { ...progress, operationId: "stale" } } as never);
      handler({ event: "mod-operation-progress", id: 1, payload: progress } as never);
      return dispose;
    });
    vi.mocked(invoke).mockRejectedValue("operation_cancelled");
    await expect(invokeImport("test", {}, { operationId: "current", onProgress }))
      .rejects.toBe("operation_cancelled");
    expect(onProgress).toHaveBeenCalledExactlyOnceWith(progress);
    expect(invoke).toHaveBeenCalledWith("test", { operationId: "current" });
    expect(dispose).toHaveBeenCalledOnce();
    expect(vi.mocked(listen).mock.invocationCallOrder.at(-1)!)
      .toBeLessThan(vi.mocked(invoke).mock.invocationCallOrder.at(-1)!);
  });
});
