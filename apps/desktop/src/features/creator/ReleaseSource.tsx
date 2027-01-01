import { ExternalLink, RefreshCw, Search, Undo2 } from "lucide-react";
import { useState } from "react";
import { t } from "../../i18n";
import { FolderNote } from "./FolderReport";
import type { ReleaseDraft } from "./releaseDraft";
import type { ModCreator } from "./useModCreator";

/** Asks for the repository of a mod whose files are already in a release. */
export function ReleaseAddress({ creator }: { creator: ModCreator }) {
  const { working } = creator;
  const [address, setAddress] = useState("");
  return (
    <form className="creator-choice" onSubmit={(event) => {
      event.preventDefault();
      if (address.trim() && !working) creator.readRelease(address);
    }}>
      <h3>{t("Ya están en una Release")}</h3>
      <p>{t("Si has subido tus archivos a una Release de GitHub, pega su dirección y elige cuáles son opcionales. No hace falta descargarlos.")}</p>
      <label className="creator-address">
        {t("Dirección de GitHub")}
        <input value={address} maxLength={300} disabled={working} spellCheck={false}
          placeholder="https://github.com/…" onChange={(event) => setAddress(event.target.value)} />
      </label>
      <button className="secondary-button" type="submit" disabled={working || !address.trim()}>
        <Search size={16} />
        {t("Ver sus archivos")}
      </button>
    </form>
  );
}

/** The release that was read, and the files of it that cannot be used. */
export function ChosenRelease({ creator, release }: { creator: ModCreator; release: ReleaseDraft }) {
  const { working } = creator;
  const { repository, version, files, leftOut } = release;
  const page = "https://github.com/" + repository;
  return <>
    <div className="creator-folder creator-repository">
      <strong>{repository}</strong>
      <span>{version}</span>
      <a href={page + "/releases/latest"} target="_blank" rel="noopener noreferrer">
        {t("Ver en GitHub")}
        <ExternalLink size={14} aria-hidden="true" />
      </a>
    </div>
    <p>{t("Siempre se usa la última Release del repositorio.")}</p>
    <div className="creator-actions">
      <button className={files.length ? "secondary-button" : "primary-button"} type="button" disabled={working}
        onClick={() => creator.readRelease(page)}>
        <RefreshCw size={16} />
        {t("Volver a mirar")}
      </button>
      <button className="secondary-button" type="button" disabled={working} onClick={creator.leaveFolder}>
        <Undo2 size={16} />
        {t("Usar otros archivos")}
      </button>
    </div>
    {(leftOut.length > 0 || !files.length) && <ul className="folder-report" role="status">
      <FolderNote kind={files.length ? "info" : "warning"} files={leftOut.length ? leftOut : undefined}>
        {files.length ? t("Estos archivos no tienen nada para este juego, así que no se usan.")
          : t("En esa Release no hay nada para este juego.")}
        {" "}
        {requirements(creator.draft.game)}
      </FolderNote>
    </ul>}
  </>;
}

function requirements(game: string): string {
  return game === "kh3-remind" || game === "kh-0.2-birth-by-sleep"
    ? t("Tienen que ser .pak, o .zip con archivos .pak dentro. No se pueden usar los .rar ni los instaladores.")
    : t("Tienen que ser .zip, con las mismas carpetas que en el juego. No se pueden usar los .rar ni los instaladores.");
}
