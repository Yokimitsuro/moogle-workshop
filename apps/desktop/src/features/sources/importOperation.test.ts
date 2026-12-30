import { describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { setLocalePreference } from "../../i18n";
import { invokeImport, type ImportProgress } from "../../api/operations";
import { ImportProgressPanel, isImportCancelled, operationPercent } from "./importOperation";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const progress: ImportProgress = {
  operationId: "current", stage: "verifying", completed: 2, total: 8, cancellable: true,
};

describe("import operation progress", () => {
  it("shows a download in megabytes and other work as a percentage", () => {
    const panel = (next: Partial<ImportProgress>) => renderToStaticMarkup(createElement(ImportProgressPanel, {
      progress: { ...progress, ...next }, cancelling: false, cancel: async () => undefined,
    }));
    setLocalePreference("en");
    expect(panel({ stage: "downloading", completed: 12_430_000, total: null })).toContain("<span>12.4 MB</span>");
    expect(panel({ stage: "downloading", completed: 12_430_000, total: 80_524_149 })).toContain("<span>12.4 / 80.5 MB · 15%</span>");
    const git = panel({ stage: "receiving", completed: 96_100_000, total: 192_200_000 });
    expect(git).toContain("<span>96.1 MB · 50%</span>");
    expect(git).toContain('value="50"');
    expect(panel({})).toContain("<span>25%</span>");
  });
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
