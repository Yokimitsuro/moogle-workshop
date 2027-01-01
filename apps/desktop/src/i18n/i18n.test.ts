import { describe, expect, it } from "vitest";
import { availableLocales, catalogs, localeNames, readPreference, resolveLocale, translate } from ".";
import { english } from "./locales/en";

/** Every interface file that can show text. */
const sources = import.meta.glob<string>(["../**/*.{ts,tsx}", "!../**/*.test.{ts,tsx}", "!./**"], {
  query: "?raw", import: "default", eager: true,
});

/** The ones that only the native side sends. */
const nativeMessages = new Set([
  "Los perfiles vinculados han cambiado. Revisa el aviso y confirma de nuevo.",
  "Incluye scripts o binarios. Se importan solo como contenido inerte; no se ejecutan ni se instalan automáticamente.",
  "No se pudo acceder al repositorio público. Comprueba la URL exacta: puede no existir, ser privado o requerir permisos. No se ha leído su mod.yml.",
  "Los textos en japonés de las escenas no se incluyen todavía.",
  "Faltan archivos del mod en su repositorio. Esos cambios no se incluyen.",
  "Algunos cambios indican varios archivos para el mismo sitio. Solo se usa el primero.",
  "Los archivos que usa este mod no están en su repositorio. Mira en su página si hay que crearlos antes con un programa del autor.",
  "El repositorio no contiene mod.yml en su raíz",
  "Este archivo tiene varios mods. Extráelo e importa cada uno por separado.",
  "No se reconoce este mod. Debe tener un solo mod.yml, o las carpetas de un mod de 358/2 Days (PC), coded (PC) o Melody of Memory.",
  "Este mod incluye un programa (DLL). El juego solo lo usa si activas el código nativo en su página de mods.",
  "Este mod incluye programas. No se instalan.",
  "Este mod incluye un archivo de tu partida. No se instala, para no perder la tuya.",
  "Este mod se hizo con otra versión del juego. Puede que algo no funcione.",
  "Este mod también cambia el programa del juego. Esos cambios no se incluyen.",
]);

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
    const panel = sources["../features/settings/LanguagePanel.tsx"];
    expect(panel).not.toContain('t("Sistema")');
    expect(panel).toContain("aria-pressed={locale === choice}");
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
    expect(Object.keys(sources).length).toBeGreaterThan(80);
    for (const [file, source] of Object.entries(sources)) {
      for (const match of source.matchAll(/(?:\bt\(|direction: "\w+", label: )"((?:\\.|[^"\\])*)"/g)) {
        const key = JSON.parse('"' + match[1] + '"') as string;
        expect(Object.hasOwn(english, key), `${file}: ${key}`).toBe(true);
      }
    }
  });
  it("has no message that nobody shows", () => {
    const interfaceText = Object.values(sources).join("\n");
    for (const key of Object.keys(english)) {
      const written = JSON.stringify(key).slice(1, -1);
      expect(interfaceText.includes(written) || nativeMessages.has(key), key).toBe(true);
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
    const sameInBoth = new Set(["Mod", "Español", "English", "General", "{hours} h {minutes} min", "{munny} munny"]);
    for (const [key, message] of Object.entries(english)) {
      if (!sameInBoth.has(key)) expect(message, key).not.toBe(key);
    }
  });
});
