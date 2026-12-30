import { Check, Palette } from "lucide-react";
import { t } from "../../i18n";
import { themeIds, themes, themeStyle, useTheme } from "../themes/themes";
import { CustomThemeChoice } from "./CustomThemeChoice";

export function ThemePanel() {
  const { theme, setTheme } = useTheme();
  return (
    <section className="preferences-panel" aria-labelledby="theme-title">
      <h2 id="theme-title"><Palette size={20} /> {t("Tema")}</h2>
      <p>{t("Cambia los colores y el fondo de la aplicación. Hay uno por cada Kingdom Hearts, y también puedes poner tu propia imagen.")}</p>
      <div className="theme-grid" role="group" aria-labelledby="theme-title">
        {themeIds.map((choice) => (
          <button key={choice} type="button" className="theme-choice" style={themeStyle(choice)}
            aria-pressed={theme === choice} onClick={() => setTheme(choice)}>
            {themes[choice].name}
            {theme === choice && <Check aria-hidden="true" />}
          </button>
        ))}
        <CustomThemeChoice />
      </div>
    </section>
  );
}
