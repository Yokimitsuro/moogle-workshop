import type { CodeReview } from "../../api/play";
import { t } from "../../i18n";

/** Asks before mods run code in the game. */
export function CodeReviewPanel({ review, acknowledged, setAcknowledged }: {
  review: CodeReview; acknowledged: boolean; setAcknowledged: (value: boolean) => void;
}) {
  const { mods, installPanacea, existingRuntime, replacementFiles } = review;
  const replacesLoader = replacementFiles.some((file) => /\.dll$/i.test(file));
  // Plugins run on Panacea alone; only scripts bring LuaBackend with it.
  const usesLua = mods.some((mod) => mod.files.some((file) => /^scripts\//i.test(file)));
  return <section className="lua-runtime-consent">
    <h3>{mods.length > 0 ? t("Este perfil incluye mods que ejecutan código")
      : t("Este perfil necesita un cargador de mods")}</h3>
    {mods.length > 0 && <>
      <ul className="lua-mod-list">{mods.map((mod, index) => <li key={index}>
        <strong>{mod.name}</strong>{mod.changed && <span>{t("Nuevo o cambiado")}</span>}
      </li>)}</ul>
      <p>{t("Funcionan dentro del juego y pueden abrir tus archivos o conectarse a internet. Usa solo mods de confianza y guarda una copia de tus partidas.")}</p>
    </>}
    {review.loaderChanged && <p>{t("El cargador de mods ha cambiado desde tu última autorización.")}</p>}
    {installPanacea
      ? <p>{t("Se instalará Panacea, el cargador de mods. La primera vez se descargan unos 80 MB. Al jugar sin mods se quita.")}</p>
      : !existingRuntime && <p>{t("Se descargará e instalará LuaBackend, el cargador que usan estos mods. Al jugar sin mods se quita.")}</p>}
    {replacesLoader && <p>{t("El cargador que ya tienes se guardará y volverá al jugar sin mods. Hasta entonces no funcionará en los juegos de esta colección.")}</p>}
    <p>{t("Solo se te volverá a preguntar si algo cambia. Puedes retirar el permiso en Ajustes.")}</p>
    <details className="lua-technical-details">
      <summary>{t("Detalles técnicos")}</summary>
      {mods.map((mod, index) => <div key={index}>
        <strong>{mod.name}</strong>
        <ul className="lua-script-list">{mod.files.map((file) => <li key={file}>{file}</li>)}</ul>
      </div>)}
      {!existingRuntime && <p>{[installPanacea && `Panacea ${review.panaceaVersion ?? ""}`,
        (!installPanacea || usesLua) && `LuaBackend Hook ${review.version}`].filter(Boolean).join(" · ")}</p>}
      {replacementFiles.length > 0 && <div>
        <strong>{t("Archivos que se guardan y se recuperan al jugar sin mods")}</strong>
        <ul className="lua-script-list">{replacementFiles.map((file) => <li key={file}>{file}</li>)}</ul>
      </div>}
    </details>
    <label className="lua-consent-checkbox"><input type="checkbox" checked={acknowledged}
      onChange={(event) => setAcknowledged(event.target.checked)} />
      <span>{mods.length > 0 ? t("Confío en estos mods y quiero usarlos.")
        : t("Quiero instalar el cargador de mods.")}</span>
    </label>
  </section>;
}
