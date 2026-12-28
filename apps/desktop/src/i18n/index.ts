import { useSyncExternalStore } from "react";
import { english } from "./locales/en";
import { japanese } from "./locales/ja";
import { french } from "./locales/fr";
import { german } from "./locales/de";
import { italian } from "./locales/it";
import { portuguese } from "./locales/pt";

export const availableLocales = ["en", "es", "ja", "fr", "de", "it", "pt"] as const;
export type Locale = (typeof availableLocales)[number];
// No saved choice means automatic detection, never a separate UI option.
export type LocalePreference = Locale | null;
export const localeNames: Record<Locale, string> = {
  en: "English", es: "Español", ja: "日本語", fr: "Français",
  de: "Deutsch", it: "Italiano", pt: "Português",
};
export const catalogs: Partial<Record<Locale, Record<string, string>>> = {
  en: english, ja: japanese, fr: french, de: german, it: italian, pt: portuguese,
};
const storageKey = "moogle-workshop.locale";
const listeners = new Set<() => void>();

export function resolveLocale(preference: LocalePreference, languages: readonly string[]): Locale {
  if (preference !== null) return preference;
  const primary = (languages[0] ?? "").trim().toLowerCase().split(/[-_]/)[0];
  return readPreference(primary) ?? "en";
}

export function readPreference(value: string | null): LocalePreference {
  return availableLocales.find((locale) => locale === value) ?? null;
}

function loadPreference(): LocalePreference {
  try { return readPreference(globalThis.localStorage?.getItem(storageKey) ?? null); }
  catch { return null; }
}

let preference = loadPreference();
function systemLanguages(): readonly string[] {
  if (typeof navigator === "undefined") return [];
  return navigator.languages?.length ? navigator.languages : [navigator.language];
}
let locale = resolveLocale(preference, systemLanguages());
function snapshot() { return preference + ":" + locale; }

function notify() {
  locale = resolveLocale(preference, systemLanguages());
  if (typeof document !== "undefined") document.documentElement.lang = locale;
  for (const listener of listeners) listener();
}

export function setLocalePreference(next: Locale) {
  preference = readPreference(next);
  try {
    if (preference === null) globalThis.localStorage?.removeItem(storageKey);
    else globalThis.localStorage?.setItem(storageKey, preference);
  } catch { /* Session-only preference. */ }
  notify();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

if (typeof window !== "undefined") {
  window.addEventListener("languagechange", notify);
  window.addEventListener("storage", (event) => {
    if (event.key === storageKey || event.key === null) { preference = loadPreference(); notify(); }
  });
  notify();
}

export function useLocale() {
  useSyncExternalStore(subscribe, snapshot, snapshot);
  return { locale, preference, setPreference: setLocalePreference };
}

export function translate(key: string, language: Locale, values: Record<string, string | number> = {}): string {
  const catalog = catalogs[language];
  const message = language === "es" ? key
    : catalog && Object.hasOwn(catalog, key) ? catalog[key]
    : Object.hasOwn(english, key) ? english[key] : key;
  return message.replace(/\{(\w+)\}/g, (placeholder, name: string) =>
    Object.prototype.hasOwnProperty.call(values, name) ? String(values[name]) : placeholder);
}

export function currentLocale(): Locale {
  return locale;
}

export function t(key: string, values?: Record<string, string | number>): string {
  return translate(key, locale, values);
}
