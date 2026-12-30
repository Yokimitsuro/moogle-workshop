import { Check, ImagePlus, Trash2 } from "lucide-react";
import { useRef, useState } from "react";
import { t } from "../../i18n";
import { readPicture } from "../themes/picture";
import { themeStyle, useTheme } from "../themes/themes";

/** The theme with a picture of the player. It goes after the other ones, in the same grid. */
export function CustomThemeChoice() {
  const { theme, custom, setTheme, setCustom } = useTheme();
  const [error, setError] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const isActive = theme === "custom" && custom !== null;

  async function use(file: File) {
    setError(null);
    try {
      const picture = await readPicture(file);
      if (!setCustom({ wide: custom?.wide ?? true, ...picture })) {
        setError(t("No se ha podido guardar la imagen. Prueba con otra más pequeña."));
      }
    } catch {
      setError(t("No se puede usar esa imagen. Prueba con un PNG, un JPG o un WebP."));
    }
  }

  return <>
    <button type="button" className={"theme-choice " + (custom ? "own" : "empty")} aria-pressed={isActive}
      style={custom ? themeStyle("custom") : undefined}
      onClick={() => { if (custom) setTheme("custom"); else input.current?.click(); }}>
      {!custom && <ImagePlus aria-hidden="true" />}
      {custom ? t("Tu imagen") : t("Pon tu propia imagen")}
      {isActive && <Check aria-hidden="true" />}
    </button>
    <input ref={input} type="file" hidden accept="image/png,image/jpeg,image/webp,image/avif,image/bmp,image/gif"
      onChange={(event) => {
        const [file] = event.target.files ?? [];
        // The same file can be chosen again.
        event.target.value = "";
        if (file) void use(file);
      }} />
    {isActive && <div className="custom-theme">
      <button type="button" className="secondary-button" onClick={() => input.current?.click()}>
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
