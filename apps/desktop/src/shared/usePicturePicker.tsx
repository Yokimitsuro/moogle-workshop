import { useRef, useState } from "react";
import { t } from "../i18n";

/** Asks for a picture of the computer. `keep` returns false when there is no room for it. */
export function usePicturePicker(keep: (file: File) => Promise<boolean>) {
  const [error, setError] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);

  async function use(file: File) {
    setError(null);
    try {
      if (!await keep(file)) setError(t("No se ha podido guardar la imagen. Prueba con otra más pequeña."));
    } catch {
      setError(t("No se puede usar esa imagen. Prueba con un PNG, un JPG o un WebP."));
    }
  }

  return {
    error,
    /** For a picture that is already here, such as one that was pasted. */
    use,
    choose: () => input.current?.click(),
    /** It is not seen, but it has to be in the page. */
    picker: <input ref={input} type="file" hidden accept="image/png,image/jpeg,image/webp,image/avif,image/bmp,image/gif"
      onChange={(event) => {
        const [file] = event.target.files ?? [];
        // The same file can be chosen again.
        event.target.value = "";
        if (file) void use(file);
      }} />,
  };
}
