import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ExternalLink, FileArchive } from "lucide-react";
import type { ModSummary } from "./types";
import { t } from "./i18n";
import { artworkThumbnail } from "./artworkThumbnail";
import { gameLabels } from "./gameLabels";
import { gameStyle } from "./themes";

interface Presentation { description: string | null; repositoryUrl: string | null; icon: string | null; previews: string[] }
const empty: Presentation = { description: null, repositoryUrl: null, icon: null, previews: [] };
const basicCache = new Map<string, Promise<Presentation>>();
const previewCache = new Map<string, Promise<Presentation>>();
let requests = 0;
const waiting: (() => void)[] = [];

async function fetchPresentation(mod: ModSummary, previews: boolean): Promise<Presentation> {
  if (!("__TAURI_INTERNALS__" in window)) return empty;
  if (requests >= 2) await new Promise<void>((resolve) => waiting.push(resolve));
  else requests++;
  try {
    const presentation = await invoke<Presentation>("get_mod_presentation", {
      modId: mod.id, version: mod.version, includePreviews: previews,
    });
    return { ...presentation, icon: await artworkThumbnail(presentation.icon) };
  } finally {
    const next = waiting.shift();
    if (next) next(); else requests--;
  }
}

function cachedPresentation(mod: ModSummary, previews: boolean) {
  const cache = previews ? previewCache : basicCache;
  const key = JSON.stringify([mod.id, mod.version, mod.path]);
  let request = cache.get(key);
  if (!request) {
    request = fetchPresentation(mod, previews).catch((error: unknown) => { cache.delete(key); throw error; });
    cache.set(key, request);
    const capacity = previews ? 4 : 32;
    while (cache.size > capacity) cache.delete(cache.keys().next().value!);
  }
  return request;
}

export function useModPresentation(mod: ModSummary | undefined, previews = false, enabled = true) {
  const [result, setResult] = useState<{ key: string; data: Presentation; failed: boolean } | null>(null);
  const key = mod ? JSON.stringify([mod.id, mod.version, mod.path, previews]) : "";
  useEffect(() => {
    if (!mod || !enabled) return;
    let cancelled = false;
    void cachedPresentation(mod, previews).then(
      (data) => { if (!cancelled) setResult({ key, data, failed: false }); },
      () => { if (!cancelled) setResult({ key, data: empty, failed: true }); },
    );
    return () => { cancelled = true; };
  }, [mod, key, previews, enabled]);
  return {
    data: result?.key === key ? result.data : empty,
    loading: !!mod && enabled && result?.key !== key,
    failed: result?.key === key && result.failed,
  };
}

export function useVisibleMod() {
  const ref = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(false);
  useEffect(() => {
    if (!ref.current) return;
    if (!("IntersectionObserver" in window)) { setVisible(true); return; }
    const observer = new IntersectionObserver(([entry]) => {
      if (entry.isIntersecting) { setVisible(true); observer.disconnect(); }
    }, { rootMargin: "80px" });
    observer.observe(ref.current);
    return () => observer.disconnect();
  }, []);
  return { ref, visible };
}

export function RasterImage({ source, alt, className }: { source: string; alt: string; className?: string }) {
  const [failedSource, setFailedSource] = useState<string | null>(null);
  if (failedSource === source || !/^data:image\/(?:png|jpeg|webp);base64,/.test(source)) return <FileArchive aria-hidden="true" size={24} />;
  return <img className={className} src={source} alt={alt} loading="lazy" decoding="async" onError={() => setFailedSource(source)} />;
}

export function ModArtwork({ mod, source }: { mod?: ModSummary; source?: string | null }) {
  const { ref, visible } = useVisibleMod();
  const { data } = useModPresentation(source === undefined ? mod : undefined, false, visible);
  const icon = source === undefined ? data.icon : source;
  return <div className="mod-artwork" ref={ref}>
    {icon ? <RasterImage source={icon} alt="" /> : <FileArchive aria-hidden="true" size={23} />}
  </div>;
}

export function ModDetailPanel({ mod }: { mod: ModSummary | undefined }) {
  const { data, loading, failed } = useModPresentation(mod, true);
  const [technicalOpen, setTechnicalOpen] = useState(false);
  const [sourceFailed, setSourceFailed] = useState(false);
  const openingSource = useRef(false);
  if (!mod) return null;
  async function openRepository() {
    if (!mod || openingSource.current) return;
    openingSource.current = true;
    setSourceFailed(false);
    try { await invoke("open_mod_repository", { modId: mod.id, version: mod.version }); }
    catch { setSourceFailed(true); }
    finally { openingSource.current = false; }
  }
  return <aside className="mod-detail-panel" aria-label={t("Ficha del mod")}>
    <header>
      <ModArtwork source={data.icon} />
      <div><h3>{mod.name}</h3><p>{mod.authors.join(", ")}</p></div>
    </header>
    <ModGameBadges mod={mod} />
    {loading ? <p role="status">{t("Cargando ficha…")}</p>
      : <p className="mod-description">{failed ? t("No se pudo leer la ficha del paquete.") : data.description || t("Este mod no incluye descripción.")}</p>}
    {data.repositoryUrl && <div className="mod-source">
      <span>{t("Repositorio de origen")}</span>
      <a href={data.repositoryUrl} target="_blank" rel="noopener noreferrer"
        onClick={(event) => { event.preventDefault(); void openRepository(); }}>
        <ExternalLink size={15} aria-hidden="true" />{data.repositoryUrl}
      </a>
      {sourceFailed && <p role="alert">{t("No se pudo abrir el repositorio.")}</p>}
    </div>}
    {data.previews.length > 0 && <div className="mod-preview-gallery">
      {data.previews.map((source, index) => <RasterImage key={index} source={source} alt={t("Vista previa de {name}", { name: mod.name })} />)}
    </div>}
    <details className="mod-technical-details" onToggle={(event) => setTechnicalOpen(event.currentTarget.open)}>
      <summary>{t("Detalles técnicos")}</summary>
      <p>{t("Versión")}: {mod.version}</p>
      {technicalOpen && <ModFiles mod={mod} />}
    </details>
  </aside>;
}

export function ModGameBadges({ mod }: { mod: ModSummary }) {
  const games = [...new Set(mod.variants.flatMap((variant) => variant.games))];
  return <div className="mod-game-badges" aria-label={t("Juego del mod")}>
    {games.map((game) => <span key={game} style={gameStyle(game)}>{gameLabels[game] ?? game}</span>)}
  </div>;
}

interface ModFile { kind: "replace" | "add" | "remove"; target: string; variant: string }
interface FilePage { total: number; offset: number; files: ModFile[] }

function ModFiles({ mod }: { mod: ModSummary }) {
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
          {mod.variants.length > 1 && <small>{file.variant}</small>}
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
