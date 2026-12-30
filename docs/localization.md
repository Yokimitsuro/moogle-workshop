# Interface languages

The UI supports English, Spanish, Japanese, French, German, Italian and Portuguese.
Without a saved manual choice, it uses the primary language exposed by the desktop
WebView or browser (navigator.languages, then navigator.language). Regional tags
resolve to their base language: ja-JP to Japanese, fr-CA to French, pt-BR and pt-PT
to Portuguese. Unrecognized or missing languages fall back to English.
There is no geolocation or network lookup.

Settings offers only actual languages, labelled in their native language.
There is no System button. The detected language is already selected. Selecting a
language manually overrides automatic detection and persists in localStorage.
Old saved "system" preferences migrate to no manual choice. Buttons are
controller-focusable and changes take effect without restart.
Storage failure keeps a working session-only preference. The document language
is updated for assistive technology.

Messages live in apps/desktop/src/i18n/locales/, keyed by their Spanish source
text. Missing translations fall back to English, then to the original string for
unknown user/diagnostic content. Dynamic parameters go through t(message, values). Mod titles, descriptions,
profile names, repository URLs and paths are user content and must not be
automatically translated. Low-level third-party diagnostics may remain in their
original language.

To add a language, copy a file of `locales/`, translate it, and add it to
`availableLocales`, `localeNames` and `catalogs` in `apps/desktop/src/i18n/index.ts`.

A test checks that every language has every message, with the same parameters, and that no
message is unused. The translations have not been reviewed by native speakers: corrections
are welcome.
