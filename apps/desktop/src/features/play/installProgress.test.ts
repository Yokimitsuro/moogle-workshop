import { describe, expect, it } from "vitest";
import { cancellationProgressLabel, installProgressDetail, installProgressPercent, needsRecovery } from "./installProgress";
import { t } from "../../i18n";
import appSource from "../../app/App.tsx?raw";
import productCardSource from "../installations/ProductCard.tsx?raw";

describe("installation controls", () => {
  it("only an interrupted transaction needs recovery", () => {
    for (const state of ["committed", "committing", "rolling_back", "backed_up"]) {
      const status = { transactions: [{ id: "t", state, files: ["Image/dt/kh1_first.pkg"] }] };
      expect(needsRecovery(status)).toBe(state !== "committed");
    }
  });
  it("reports cumulative progress across transaction files", () => {
    const progress = { operationId: "op", phase: "installing", completed: 50, total: 100,
      entry: 3, entries: 10, cancellable: true };
    expect(installProgressPercent(progress)).toBe(50);
    expect(installProgressDetail(progress)).toBe("3/10 · 50%");
    expect(installProgressDetail({ ...progress, phase: "downloading-panacea", entries: 0,
      completed: 12_430_000, total: 80_524_149 })).toMatch(/^12[.,]4 \/ 80[.,]5 MB · 15%$/);
    expect(installProgressPercent({ ...progress, entry: 10, completed: 100 })).toBe(100);
    expect(installProgressPercent({ ...progress, entry: 0, entries: 0 })).toBe(50);
  });
  it("does not claim restoration started while a read-only cancellation is stopping", () => {
    const progress = { operationId: "op", phase: "cancelling", completed: 50, total: 100,
      entry: 3, entries: 10, cancellable: false };
    expect(cancellationProgressLabel(progress)).toBe(t("Deteniendo antes de modificar más archivos…"));
    expect(cancellationProgressLabel({ ...progress, phase: "restoring" }))
      .toBe(t("Cancelación solicitada; restaurando los cambios ya iniciados…"));
  });
  it("keeps recovery reachable from Settings without a profile", () => {
    // Messages after an interrupted preparation send the player there.
    expect(appSource).toContain("onRestore={setRestoring}");
    expect(appSource).toContain("<GameRecovery root={restoring}");
    expect(productCardSource).toContain("onRestore(root)");
  });
});
