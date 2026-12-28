import { describe, expect, it } from "vitest";
import { cancellationProgressLabel, canApply, installProgressDetail, installProgressPercent, needsRecovery } from "./ProfileInstallation";
import { t } from "../../i18n";
import appSource from "../../app/App.tsx?raw";
import productCardSource from "../installations/ProductCard.tsx?raw";
import type { ProfileSummary } from "../../types";
const profile: ProfileSummary = {
  id: "p", name: "Voice", productId: "kh-1.5-2.5", edition: "pc-hd-1.5-2.5", gameId: "kh1-final-mix",
  mods: [{ id: "voice", version: "1.0.0", name: "Voice", variantId: "main", enabled: true, priority: 1 }],
};
describe("installation controls", () => {
  it("requires a completed status check and a compatible enabled profile", () => {
    expect(canApply(null, profile)).toBe(false);
    expect(canApply({ transactions: [] }, profile)).toBe(true);
    expect(canApply({ transactions: [] }, { ...profile, gameId: "kh2-final-mix" })).toBe(false);
    expect(canApply({ transactions: [] }, { ...profile, mods: [] })).toBe(false);
    expect(canApply({ transactions: [] }, null)).toBe(false);
  });
  it("installed and interrupted transactions block another apply", () => {
    for (const state of ["committed", "committing", "rolling_back", "backed_up"]) {
      const status = { transactions: [{ id: "t", state, files: ["Image/dt/kh1_first.pkg"] }] };
      expect(canApply(status, profile)).toBe(false);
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
    expect(appSource).toContain("<ProfileInstallation root={restoring} profile={null}");
    expect(productCardSource).toContain("onRestore(installed.root)");
  });
});
