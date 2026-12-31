import { useState } from "react";
import { t } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import type { RepositoryReview } from "../../types";

export function RepositoryFiles({ review }: { review: RepositoryReview }) {
  const [expanded, setExpanded] = useState(false);
  return (
    <details className="repository-files" onToggle={(event) => setExpanded(event.currentTarget.open)}>
      <summary>{t("Archivos que modifica ({count})", { count: review.files.length })}</summary>
      {expanded && <div className="repository-files-content">
        <p>{t("Añadirlo a tu biblioteca no modifica el juego.")}</p>
        {review.scripts.length > 0 && <p>{t("Ejecuta código en el juego. Se te pedirá permiso antes de usarlo.")}</p>}
        {review.warnings.map((warning) => <p className="source-game-warning" key={warning}>{explainError(warning)}</p>)}
        <ul>{review.files.map((path) => <li key={path}><code>{path}</code></li>)}</ul>
      </div>}
    </details>
  );
}
