import { Globe2 } from "lucide-react";
import { availableLocales, localeNames, t, useLocale } from "../../i18n";

export function LanguagePanel() {
  const { locale, setPreference } = useLocale();
  return (
    <section className="preferences-panel" aria-label={t("Idioma de la aplicación")}>
      <div>
        <h2><Globe2 size={20} /> {t("Idioma")}</h2>
        <p>{t("Se detecta automáticamente. Puedes cambiarlo aquí.")}</p>
      </div>
      <div className="game-filter" role="group" aria-label={t("Idioma de la aplicación")}>
        {availableLocales.map((choice) => (
          <button key={choice} type="button" lang={choice} aria-pressed={locale === choice}
            onClick={() => setPreference(choice)}>
            {localeNames[choice]}
          </button>
        ))}
      </div>
    </section>
  );
}
