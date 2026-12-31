import { Save } from "lucide-react";
import { t } from "../../i18n";

/** Saves cannot be edited yet. The page only says what is coming. */
export function SaveEditorView() {
  return <section id="saves">
    <div className="section-heading">
      <h1>{t("Editor de partidas")}</h1>
    </div>
    <div className="empty-state">
      <Save size={34} aria-hidden="true" />
      <strong>{t("Próximamente")}</strong>
      <p>{t("Aquí podrás editar las partidas guardadas de tus juegos. Todavía lo estamos preparando.")}</p>
    </div>
  </section>;
}
