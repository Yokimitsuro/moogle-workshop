import { FileArchive } from "lucide-react";
import { t } from "../../i18n";
import { formatBytes } from "../../shared/formatBytes";
import type { PakSourceReview } from "../../types";

export function PakSourceSummary({ review }: { review: PakSourceReview }) {
  return <section className="repository-mod-summary" aria-label={t("Resumen del archivo PAK")}>
    <div className="repository-mod-copy">
      <header>
        <FileArchive size={34} aria-hidden="true" />
        <div>
          <h3>{review.title}</h3>
          <p>{t("{count} archivos PAK · {size}", {
            count: review.files.length,
            size: formatBytes(review.files.reduce((total, file) => total + file.size, 0)),
          })}</p>
        </div>
      </header>
      <p>{t("Todos los archivos PAK se añadirán juntos como un solo mod. Añadirlo no modifica el juego.")}</p>
      <details className="repository-files">
        <summary>{t("Archivos PAK ({count})", { count: review.files.length })}</summary>
        <div className="repository-files-content">
          <ul>{review.files.map((file) => <li key={file.archivePath}>
            <code>{file.archivePath}</code> · {formatBytes(file.size)}
          </li>)}</ul>
        </div>
      </details>
    </div>
  </section>;
}
