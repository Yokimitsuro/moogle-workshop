import { useState } from "react";
import { Save } from "lucide-react";
import { openSavesFolder } from "../../api/saves";
import { t } from "../../i18n";
import { errorText, explainError } from "../../shared/nativeErrors";

/** Opens the folder with the saves of the profiles. */
export function SavesFolderPanel() {
  const [error, setError] = useState<string | null>(null);
  return <section className="preferences-panel storage-folder" aria-labelledby="saves-folder-title">
    <h2 id="saves-folder-title"><Save size={20} /> {t("Partidas de los perfiles")}</h2>
    <p>{t("Aquí están las de los perfiles con partidas propias, y las últimas copias de las tuyas.")}</p>
    <div className="storage-folder-actions">
      <button type="button" className="secondary-button" onClick={() => {
        setError(null);
        openSavesFolder().catch((reason: unknown) => setError(errorText(reason)));
      }}>{t("Abrir carpeta")}</button>
    </div>
    {error && <p className="installation-error" role="alert">{explainError(error)}</p>}
  </section>;
}
