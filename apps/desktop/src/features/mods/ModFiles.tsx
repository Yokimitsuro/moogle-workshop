import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { t } from "../../i18n";
import { shortGameLabels } from "../../shared/gameLabels";
import type { ModSummary } from "../../types";

interface ModFile { kind: "replace" | "add" | "remove"; target: string; variant: string }
interface FilePage { total: number; offset: number; files: ModFile[] }

export function ModFiles({ mod }: { mod: ModSummary }) {
  const [offset, setOffset] = useState(0);
  const [page, setPage] = useState<FilePage | null>(null);
  const [failed, setFailed] = useState(false);
  const [retry, setRetry] = useState(0);
  const scroll = useRef<HTMLDivElement>(null);
  const loading = !failed && page?.offset !== offset;
  useEffect(() => { scroll.current?.scrollTo({ top: 0 }); }, [page]);
  useEffect(() => {
    let cancelled = false;
    setFailed(false);
    void invoke<FilePage>("get_mod_files", { modId: mod.id, version: mod.version, offset })
      .then((result) => {
        if (!cancelled) setPage(result);
      }, () => { if (!cancelled) setFailed(true); });
    return () => { cancelled = true; };
  }, [mod.id, mod.version, mod.path, offset, retry]);
  /** The same mod can change different files in each game. */
  function gameOf(variantId: string) {
    const games = mod.variants.find((variant) => variant.id === variantId)?.games ?? [];
    return games.map((game) => shortGameLabels[game] ?? game).join(", ") || variantId;
  }
  const kindLabels = { replace: t("Sustituye"), add: t("Añade"), remove: t("Elimina") };
  return <section className="mod-files">
    <h4>{t("Archivos que modifica")}</h4>
    <p>{t("Cambios declarados por el mod; no significa que estén aplicados.")}</p>
    {failed ? <div role="alert">
      <p>{t("No se pudo leer la lista de archivos.")}</p>
      <button type="button" className="secondary-button" onClick={() => { setFailed(false); setRetry((value) => value + 1); }}>{t("Reintentar lectura")}</button>
    </div> : loading ? <p role="status">{t("Cargando archivos…")}</p> : page && !page.total ? <p>{t("No hay archivos declarados.")}</p> : null}
    <div ref={scroll} className="mod-files-scroll" role="region" aria-label={t("Archivos que modifica")} aria-busy={loading}
      hidden={loading || failed || !page?.total}>
      <ul>
        {page?.files.map((file, index) => <li key={page.offset + index} tabIndex={0}>
          <span className={"mod-file-kind " + file.kind}>{kindLabels[file.kind]}</span>
          <code>{file.target}</code>
          {mod.variants.length > 1 && <small>{gameOf(file.variant)}</small>}
        </li>)}
      </ul>
    </div>
    {page && page.total > 0 && <div className="mod-files-paging">
      <span role="status">{t("Archivos {first}–{last} de {total}", { first: page.offset + 1, last: page.offset + page.files.length, total: page.total })}</span>
      {page.total > 100 && <>
        <button type="button" className="secondary-button" aria-disabled={loading || failed || offset === 0}
          onClick={() => { if (!loading && !failed && offset > 0) setOffset(offset - 100); }}>{t("Anteriores")}</button>
        <button type="button" className="secondary-button" aria-disabled={loading || failed || offset + 100 >= page.total}
          onClick={() => { if (!loading && !failed && offset + 100 < page.total) setOffset(offset + 100); }}>{t("Siguientes")}</button>
      </>}
    </div>}
  </section>;
}
