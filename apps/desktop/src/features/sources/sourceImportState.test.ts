/// <reference types="node" />
import { describe, expect, it } from "vitest";
import panelSource from "./SourceReviewPanel.tsx?raw";
import importSource from "./useSourceImport.ts?raw";
import { readFileSync } from "node:fs";
import { needsDecision, sourceImportState } from "./sourceImportState";
import { availableLocales, translate } from "../../i18n";

const styles = readFileSync(new URL("../../styles/buttons.css", import.meta.url), "utf8");

const ready = {
  kind: "git-repository" as const, review: { canImport: true }, game: "kh2-final-mix",
  riskAccepted: true, downloading: false, operationActive: false, imported: false,
};

describe("source import availability", () => {
  it("blocks unsupported repositories without claiming work is running", () => {
    expect(sourceImportState({ ...ready, review: { canImport: false } }))
      .toEqual({ disabled: true, unsupported: true, busy: false });
  });
  it("enables compatible repositories after consent and game selection", () => {
    expect(sourceImportState(ready)).toEqual({ disabled: false, unsupported: false, busy: false });
    expect(sourceImportState({ ...ready, kind: "legacy-archive" }))
      .toEqual({ disabled: false, unsupported: false, busy: false });
  });
  it("only marks an actual source import or review as busy", () => {
    expect(sourceImportState({ ...ready, downloading: true, operationActive: true }).busy).toBe(true);
    expect(sourceImportState({ ...ready, operationActive: true }))
      .toEqual({ disabled: true, unsupported: false, busy: false });
  });
  it("keeps consent, game selection and duplicate-import guards", () => {
    for (const change of [{ riskAccepted: false }, { game: "" }, { imported: true }, { kind: null }]) {
      expect(sourceImportState({ ...ready, ...change }).disabled).toBe(true);
    }
    expect(sourceImportState({ ...ready, review: null, game: "" }).disabled).toBe(false);
    expect(sourceImportState({ ...ready, kind: "khmod", review: null, game: "" }).disabled).toBe(false);
    expect(sourceImportState({ ...ready, kind: "unreal-pak", review: null, game: "" }).disabled).toBe(true);
    expect(sourceImportState({ ...ready, kind: "unreal-pak", review: null, game: "kh-0.2-birth-by-sleep" }).disabled).toBe(false);
    expect(sourceImportState({ ...ready, kind: "unreal-pak", review: null, game: "kh3-remind" }).disabled).toBe(false);
  });
  it("asks again only when the game is unknown or the mod cannot be added", () => {
    expect(needsDecision({ canImport: true, detectedGame: "kh2-final-mix" })).toBe(false);
    expect(needsDecision({ canImport: true, detectedGame: null })).toBe(true);
    expect(needsDecision({ canImport: false, detectedGame: "kh2-final-mix" })).toBe(true);
    expect(importSource).toContain("if (needsDecision(reviewed)) return;");
  });
  it("returns to ready after work ends or is cancelled", () => {
    expect(sourceImportState({ ...ready, downloading: true }).disabled).toBe(true);
    expect(sourceImportState(ready).disabled).toBe(false);
  });
  it("uses a busy cursor only for explicitly busy primary buttons", () => {
    expect(styles).toMatch(/\.primary-button:disabled\s*\{[^}]*cursor:\s*not-allowed/);
    expect(styles).toMatch(/\.primary-button\[aria-busy="true"\]\s*\{[^}]*cursor:\s*wait/);
    expect(panelSource).toContain("aria-busy={status.busy}");
    expect(importSource).toContain("if (!review || status.disabled) return;");
    expect(panelSource).toContain('aria-describedby={status.unsupported ? "source-import-blocked" : undefined}');
    expect(importSource).toContain('inspectLegacyArchiveSource(path, run)');
    expect(importSource).toContain('kind: "legacy-archive"');
  });
  it("translates the blocked label and explanation in every supported language", () => {
    for (const locale of availableLocales.filter((locale) => locale !== "es")) {
      for (const key of [
        "Importación no disponible",
        "Importación bloqueada: este mod requiere funciones todavía no disponibles. No hay ninguna importación en curso. Consulta los detalles de los archivos.",
      ]) expect(translate(key, locale)).not.toBe(key);
    }
  });
});
