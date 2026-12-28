import { describe, expect, it } from "vitest";
import appSource from "./App.tsx?raw";
import approvedCodeSource from "./ApprovedCode.tsx?raw";
import modCatalogSource from "./ModCatalog.tsx?raw";
import apiSource from "./api.ts?raw";
import updatesSource from "./updates.ts?raw";
import operationSource from "./importOperation.tsx?raw";
import presentationSource from "./ModPresentation.tsx?raw";
import repositorySummarySource from "./RepositoryModSummary.tsx?raw";
import profileLaunchSource from "./ProfileLaunch.tsx?raw";
import profilePlaySource from "./ProfilePlay.tsx?raw";
import profileInstallationSource from "./ProfileInstallation.tsx?raw";
import modProfileActionsSource from "./ModProfileActions.tsx?raw";
import globalSearchSource from "./GlobalSearch.tsx?raw";
import khMelonMixPanelSource from "./KhMelonMixPanel.tsx?raw";
import previewPaginationSource from "./PreviewPagination.tsx?raw";
import nativeErrorsSource from "./nativeErrors.ts?raw";
import planActionsSource from "./planActions.ts?raw";
import manualInstallationsSource from "./manualInstallations.ts?raw";
import { availableLocales, catalogs, localeNames, readPreference, resolveLocale, translate } from "./i18n";
import { english } from "./locales/en";

describe("application language", () => {
  it("uses the system language with English fallback", () => {
    expect(resolveLocale(null, ["es-ES"])).toBe("es");
    expect(resolveLocale(null, ["es_MX"])).toBe("es");
    expect(resolveLocale(null, ["en-GB"])).toBe("en");
    expect(resolveLocale(null, ["ja-JP", "es-ES"])).toBe("ja");
    expect(resolveLocale(null, ["fr-CA"])).toBe("fr");
    expect(resolveLocale(null, ["de-DE"])).toBe("de");
    expect(resolveLocale(null, ["it-IT"])).toBe("it");
    expect(resolveLocale(null, ["pt-BR"])).toBe("pt");
    expect(resolveLocale(null, ["pt_PT"])).toBe("pt");
    expect(resolveLocale(null, ["zh-CN", "es-ES"])).toBe("en");
    expect(resolveLocale(null, [])).toBe("en");
  });
  it("honors explicit language and safely loads preferences", () => {
    expect(resolveLocale("en", ["es-ES"])).toBe("en");
    expect(resolveLocale("es", ["en-US"])).toBe("es");
    expect(readPreference(null)).toBeNull();
    expect(readPreference("bad-value")).toBeNull();
    expect(readPreference("system")).toBeNull(); // Migrates the old automatic choice.
    expect(readPreference("es")).toBe("es");
    expect(readPreference("ja")).toBe("ja");
    expect(resolveLocale("fr", ["ja-JP"])).toBe("fr");
  });
  it("offers only languages, highlighting the resolved locale rather than an automatic button", () => {
    expect(availableLocales).not.toContain("system");
    expect(appSource).not.toContain('t("Sistema")');
    expect(appSource).toContain('aria-pressed={locale === choice}');
    for (const locale of availableLocales) expect(localeNames[locale]).toBeTruthy();
  });
  it("provides translated navigation in each supported language", () => {
    expect(translate("Biblioteca", "ja")).toBe("ライブラリ");
    expect(translate("Biblioteca", "fr")).toBe("Bibliothèque");
    expect(translate("Biblioteca", "de")).toBe("Bibliothek");
    expect(translate("Biblioteca", "it")).toBe("Libreria");
    expect(translate("Biblioteca", "pt")).toBe("Biblioteca");
  });
  it("translates messages and preserves supplied user names", () => {
    expect(translate("Borrar perfil", "en")).toBe("Delete profile");
    expect(translate("Borrar perfil", "es")).toBe("Borrar perfil");
    expect(translate("Ver detalles de {name}", "en", { name: "Español" }))
      .toBe("View details for Español");
    expect(translate("User-authored title", "en")).toBe("User-authored title");
    expect(translate("__proto__", "en")).toBe("__proto__");
    expect(translate("toString", "en")).toBe("toString");
  });
  it("has an English translation for every literal UI key", () => {
    for (const source of [appSource, approvedCodeSource, modCatalogSource, apiSource, updatesSource, operationSource, presentationSource, repositorySummarySource, profileLaunchSource, profilePlaySource, profileInstallationSource, modProfileActionsSource, globalSearchSource, khMelonMixPanelSource, previewPaginationSource, planActionsSource, nativeErrorsSource, manualInstallationsSource]) {
      for (const match of source.matchAll(/\bt\("((?:\\.|[^"\\])*)"/g)) {
        const key = JSON.parse('"' + match[1] + '"') as string;
        expect(Object.hasOwn(english, key), key).toBe(true);
      }
    }
  });
  it("contains every message and preserves placeholders in every catalog", () => {
    for (const [locale, catalog] of Object.entries(catalogs)) {
      expect(Object.keys(catalog).sort(), locale).toEqual(Object.keys(english).sort());
      for (const [key, value] of Object.entries(catalog)) {
        const parameters = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
        expect(value.trim(), locale + ": " + key).not.toBe("");
        expect(parameters(value), locale + ": " + key).toEqual(parameters(key));
      }
    }
  });
  it("writes every message key in Spanish, so the Spanish interface has no English text", () => {
    const sameInBoth = new Set(["Mod", "Español", "English"]);
    for (const [key, message] of Object.entries(english)) {
      if (!sameInBoth.has(key)) expect(message, key).not.toBe(key);
    }
  });
});
