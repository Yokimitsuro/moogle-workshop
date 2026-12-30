import { t } from "../../i18n";
import type { Extraction } from "./useModCreator";

/** Where the player writes the key of an encrypted game. */
export function GameKey({ extraction, working }: { extraction: Extraction; working: boolean }) {
  const { info, key, setKey } = extraction;
  if (!info.key) return null;
  return (
    <label className="creator-key">
      {info.key === "aes" ? t("Clave AES del juego") : t("Clave del juego")}
      <input value={key} maxLength={200} disabled={working} autoComplete="off" spellCheck={false}
        onChange={(event) => setKey(event.target.value)} />
      <small>
        {t("Este juego tiene sus archivos cifrados. La aplicación no incluye la clave: tienes que ponerla tú. No se guarda.")}
      </small>
    </label>
  );
}
