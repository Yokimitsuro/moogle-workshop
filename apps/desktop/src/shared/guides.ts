import { currentLocale, type Locale } from "../i18n";

const WEBSITE = "https://moogleworkshop.com";

/** The guides of the website. Each language has its own address. */
const guides = {
  /** Options, mods that need another one, and large files. */
  modOptions: {
    en: "/guides/options-and-large-files-in-mods/",
    es: "/es/guias/opciones-y-archivos-grandes-en-mods/",
    de: "/de/anleitungen/kingdom-hearts-mod-optionen-grosse-dateien/",
    fr: "/fr/guides/options-et-gros-fichiers-mods/",
    it: "/it/guide/opzioni-e-file-grandi-nelle-mod/",
    pt: "/pt/guias/opcoes-e-ficheiros-grandes-em-mods/",
    ja: "/ja/guides/options-and-large-files-in-mods/",
  },
  tools: {
    en: "/guides/publish-kingdom-hearts-tools/",
    es: "/es/guias/publicar-herramientas-kingdom-hearts/",
    de: "/de/anleitungen/kingdom-hearts-tools-veroeffentlichen/",
    fr: "/fr/guides/publier-un-outil-kingdom-hearts/",
    it: "/it/guide/pubblicare-strumenti-kingdom-hearts/",
    pt: "/pt/guias/publicar-ferramentas-kingdom-hearts/",
    ja: "/ja/guides/publish-kingdom-hearts-tools/",
  },
  saves: {
    en: "/guides/kingdom-hearts-save-editor/",
    es: "/es/guias/editor-de-partidas-kingdom-hearts/",
    de: "/de/anleitungen/kingdom-hearts-spielstand-editor/",
    fr: "/fr/guides/editeur-de-sauvegarde-kingdom-hearts/",
    it: "/it/guide/editor-salvataggi-kingdom-hearts/",
    pt: "/pt/guias/editor-de-saves-kingdom-hearts/",
    ja: "/ja/guides/kingdom-hearts-save-editor/",
  },
} satisfies Record<string, Record<Locale, string>>;

export type Guide = keyof typeof guides;

/** The address of a guide in the language of the application. `part` is where the page opens. */
export function guideUrl(guide: Guide, part?: "large-files"): string {
  return WEBSITE + guides[guide][currentLocale()] + (part ? `#${part}` : "");
}
