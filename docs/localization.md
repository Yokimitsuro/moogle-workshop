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

Tests cover fallback, manual preference, regional tags, absence of an automatic
selector, placeholders and full message catalog coverage. These initial translations
have not undergone native-speaker review. Tests were authored but not run under the current instruction
to run suites only on request or before an explicitly requested push.
