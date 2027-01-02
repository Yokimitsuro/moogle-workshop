import { Check, ImagePlus, Trash2 } from "lucide-react";
import { t } from "../../i18n";
import { usePicturePicker } from "../../shared/usePicturePicker";
import { readPicture } from "../themes/picture";
import { themeStyle, useTheme } from "../themes/themes";

/** The theme with a picture of the player. It goes after the other ones, in the same grid. */
export function CustomThemeChoice() {
  const { theme, custom, setTheme, setCustom } = useTheme();
  const isActive = theme === "custom" && custom !== null;

  const { error, choose, picker } = usePicturePicker(async (file) =>
    setCustom({ wide: custom?.wide ?? true, ...await readPicture(file) }));

  return <>
    <button type="button" className={"theme-choice " + (custom ? "own" : "empty")} aria-pressed={isActive}
      style={custom ? themeStyle("custom") : undefined}
      onClick={() => { if (custom) setTheme("custom"); else choose(); }}>
      {!custom && <ImagePlus aria-hidden="true" />}
      {custom ? t("Tu imagen") : t("Pon tu propia imagen")}
      {isActive && <Check aria-hidden="true" />}
    </button>
    {picker}
    {isActive && <div className="custom-theme">
      <button type="button" className="secondary-button" onClick={choose}>
        <ImagePlus size={16} />
        {t("Cambiar imagen")}
      </button>
      <label>
        <input type="color" value={custom.accent}
          onChange={(event) => setCustom({ ...custom, accent: event.target.value })} />
        {t("Color de los botones")}
      </label>
      <label>
        <input type="checkbox" checked={custom.wide}
          onChange={(event) => setCustom({ ...custom, wide: event.target.checked })} />
        {t("Poner la imagen en toda la ventana")}
      </label>
      <button type="button" className="secondary-button" onClick={() => setCustom(null)}>
        <Trash2 size={16} />
        {t("Quitar tu imagen")}
      </button>
    </div>}
    {error && <p className="custom-theme source-error" role="alert">{error}</p>}
  </>;
}
