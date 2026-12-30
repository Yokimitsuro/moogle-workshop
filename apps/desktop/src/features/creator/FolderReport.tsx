import { CircleCheck, Info, TriangleAlert } from "lucide-react";
import type { ReactNode } from "react";
import { t } from "../../i18n";
import { transferSize } from "../../shared/transferSize";
import type { ModFolderReview, ModPartReview } from "../../types";
import { hasFiles } from "./modDraft";

const MAX_SHOWN = 200;

function FileList({ files }: { files: string[] }) {
  const more = files.length - MAX_SHOWN;
  return (
    <details>
      <summary>{t("Ver archivos")} ({files.length})</summary>
      <ul>
        {files.slice(0, MAX_SHOWN).map((file) => <li key={file}><code>{file}</code></li>)}
        {more > 0 && <li>{t("y {count} más", { count: more })}</li>}
      </ul>
    </details>
  );
}

export function FolderNote({ kind, files, children }: { kind: "good" | "info" | "warning"; files?: string[]; children: ReactNode }) {
  const Icon = kind === "good" ? CircleCheck : kind === "info" ? Info : TriangleAlert;
  return (
    <li className={"folder-note " + kind}>
      <Icon size={18} aria-hidden="true" />
      <div>
        <p>{children}</p>
        {files && <FileList files={files} />}
      </div>
    </li>
  );
}

/** What the folder has, and what the author should look at before sharing the mod. */
export function FolderReport({ review }: { review: ModFolderReview }) {
  const { files, unchanged, leftOut, unknown, compared } = review;
  if (!files.length && hasFiles(review)) {
    return (
      <ul className="folder-report" role="status">
        <FolderNote kind="info" files={leftOut.length ? leftOut : undefined}>
          {t("El mod solo tiene opciones, así que no cambia nada hasta que el jugador active alguna.")}
        </FolderNote>
        <LastNotes review={review} />
      </ul>
    );
  }
  if (!files.length) {
    return (
      <ul className="folder-report" role="status">
        <FolderNote kind={unchanged ? "info" : "warning"} files={leftOut.length ? leftOut : undefined}>
          {unchanged
            ? t("Todavía no has cambiado ningún archivo. Cambia alguno en la carpeta y vuelve a buscar.")
            : t("En esa carpeta no hay archivos para este juego. Comprueba que has elegido el juego y la carpeta correctos.")}
        </FolderNote>
      </ul>
    );
  }
  return (
    <ul className="folder-report" role="status">
      <FolderNote kind={compared === "yes" && !unknown.length ? "good" : "info"} files={files}>
        {t("Archivos del mod: {count} · {size}.", { count: files.length, size: transferSize(review.size, null) ?? "" })}
        {compared === "yes" && !unknown.length && " " + t("Todos encajan con el juego.")}
      </FolderNote>
      <PartNotes part={review} />
      <LastNotes review={review} />
    </ul>
  );
}

/** What does not fit in the mod, or in one of its options. */
export function PartNotes({ part }: { part: ModPartReview }) {
  const { files, unchanged, leftOut, repeated, unknown } = part;
  return <>
    {unknown.length > 0 && <FolderNote kind="warning" files={unknown}>
      {unknown.length === files.length
        ? t("El juego no tiene ninguno de estos archivos. Comprueba que has elegido el juego y la carpeta correctos.")
        : t("El juego no tiene estos archivos. Si son nuevos no pasa nada; si no, revisa sus nombres y sus carpetas.")}
    </FolderNote>}
    {repeated.length > 0 && <FolderNote kind="warning" files={repeated}>
      {t("Estos archivos van al mismo sitio que otros de la carpeta, así que no se incluyen.")}
    </FolderNote>}
    {unchanged > 0 && <FolderNote kind="info">
      {t("Los demás archivos de la carpeta son iguales que los del juego, así que no se incluyen.")}
    </FolderNote>}
    {leftOut.length > 0 && <FolderNote kind="info" files={leftOut}>
      {t("El juego no usa estos archivos, así que no se incluyen.")}
    </FolderNote>}
  </>;
}

/** What is about the whole mod. */
function LastNotes({ review }: { review: ModFolderReview }) {
  return <>
    {review.compared === "no" && <FolderNote kind="info">
      {t("No hemos podido leer este juego en tu ordenador, así que no sabemos si los archivos encajan. Puedes crear el mod igualmente.")}
    </FolderNote>}
    {review.runsCode && <FolderNote kind="info">
      {t("Incluye scripts o programas. Quien use el mod tendrá que aceptarlos antes de jugar.")}
    </FolderNote>}
  </>;
}
