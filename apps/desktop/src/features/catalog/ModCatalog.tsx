import { Check, ExternalLink, FileArchive, Plus, RefreshCw, Search, Star } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type Ref } from "react";
import { getCatalogDetails, getModCatalog, openCatalogMod } from "../../api/catalog";
import { artworkThumbnail } from "../../shared/artworkThumbnail";
import { catalogGames, catalogOwner, catalogTitle, filterCatalog, gameTags, isInLibrary, type CatalogFilters } from "./catalogFilters";
import { gameLabels, shortGameLabels } from "../../shared/gameLabels";
import { currentLocale, t } from "../../i18n";
import { RasterImage } from "../mods/RasterImage";
import { useVisibleMod } from "../mods/useVisibleMod";
import { explainError } from "../../shared/nativeErrors";
import { gameStyle } from "../themes/themes";
import type { Catalog, CatalogDetails, CatalogMod, ModSummary } from "../../types";

const known = new Map<string, Promise<CatalogDetails>>();
let loading = 0;
const waiting: (() => void)[] = [];

/** Cards are completed while the player scrolls, a few at a time. */
async function fetchDetails(repository: string): Promise<CatalogDetails> {
  if (loading >= 6) await new Promise<void>((resolve) => waiting.push(resolve));
  else loading++;
  try {
    const { icon, importable } = await getCatalogDetails(repository);
    return { icon: await artworkThumbnail(icon), importable };
  } finally {
    const next = waiting.shift();
    if (next) next(); else loading--;
  }
}

function catalogDetails(repository: string): Promise<CatalogDetails> {
  let details = known.get(repository);
  if (!details) {
    details = fetchDetails(repository).catch(() => {
      // Offline or refused: a later visit tries again, and adding it explains the problem.
      known.delete(repository);
      return { icon: null, importable: true };
    });
    known.set(repository, details);
  }
  return details;
}

function VisibleCard(props: Omit<Parameters<typeof CatalogCard>[0], "details" | "artwork">) {
  const { mod } = props;
  const { ref, visible } = useVisibleMod();
  const [details, setDetails] = useState<CatalogDetails | null>(null);
  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    void catalogDetails(mod.repository).then((found) => { if (!cancelled) setDetails(found); });
    return () => { cancelled = true; };
  }, [mod.repository, visible]);
  return <CatalogCard {...props} details={details} artwork={ref} />;
}

export function CatalogCard({ mod, details, artwork, owned, busy, onAdd, onOpen }: {
  mod: CatalogMod; details: CatalogDetails | null; artwork?: Ref<HTMLDivElement>;
  owned: boolean; busy: boolean; onAdd: () => void; onOpen: () => void;
}) {
  const icon = details?.icon;
  const linkOnly = mod.linkOnly || details?.importable === false;
  const title = catalogTitle(mod.repository);
  const updated = mod.updatedAt && new Date(mod.updatedAt);
  return <article className="catalog-card">
    <header>
      <div className="mod-artwork" ref={artwork}>
        {icon ? <RasterImage source={icon} alt="" /> : <FileArchive aria-hidden="true" size={23} />}
      </div>
      <div>
        <strong className="mod-title">{title}</strong>
        <small>{catalogOwner(mod.repository)}</small>
      </div>
    </header>
    <div className="mod-game-badges">
      {mod.games.map((game) => <span key={game} style={gameStyle(game)}>{gameLabels[game] ?? game}</span>)}
    </div>
    {mod.description && <p title={mod.description}>{mod.description}</p>}
    {linkOnly && !owned && <small className="catalog-link-only">{t("Se instala siguiendo las instrucciones de su página.")}</small>}
    <footer>
      <small>
        {mod.stars > 0 && <span title={t("Estrellas en GitHub")}><Star size={13} aria-hidden="true" /> {mod.stars}</span>}
        {updated && !Number.isNaN(updated.getTime()) && <span title={t("Última actualización")}>
          {new Intl.DateTimeFormat(currentLocale(), { dateStyle: "medium" }).format(updated)}</span>}
      </small>
      {linkOnly && !owned
        ? <button type="button" className="secondary-button" onClick={onOpen}
            aria-label={t("Ver {name} en GitHub", { name: title })}>
            <ExternalLink size={15} />{t("Ver en GitHub")}
          </button>
        : <>
          <button type="button" className="icon-button" onClick={onOpen}
            aria-label={t("Ver {name} en GitHub", { name: title })} title={t("Ver en GitHub")}>
            <ExternalLink size={16} />
          </button>
          {owned
            ? <span className="catalog-owned"><Check size={15} aria-hidden="true" />{t("Ya lo tienes")}</span>
            : <button type="button" className="secondary-button" disabled={busy || !details} onClick={onAdd}
                aria-label={t("Añadir {name}", { name: title })}>
                <Plus size={15} />{t("Añadir")}
              </button>}
        </>}
    </footer>
  </article>;
}

export function ModCatalog({ library, busy, filters, onFilters, onAdd }: {
  library: ModSummary[];
  busy: boolean;
  filters: CatalogFilters;
  onFilters: (filters: CatalogFilters) => void;
  onAdd: (repository: string) => void;
}) {
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  const [searching, setSearching] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const mounted = useRef(true);

  async function load(refresh: boolean) {
    setSearching(true);
    setError(null);
    try {
      const found = await getModCatalog(refresh);
      if (mounted.current) setCatalog(found);
    } catch (reason) {
      if (mounted.current) setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      if (mounted.current) setSearching(false);
    }
  }
  useEffect(() => {
    mounted.current = true;
    void load(false);
    return () => { mounted.current = false; };
  }, []);

  const mods = catalog?.mods;
  const shown = useMemo(() => filterCatalog(mods ?? [], filters), [mods, filters]);
  const failure = error && <p className="source-error" role="alert">{explainError(error)}</p>;

  return <section id="catalog">
    <div className="section-heading">
      <div>
        <h1>{t("Catálogo")}</h1>
        <p>{t("Mods que la comunidad publica en GitHub. Moogle Workshop no los revisa: añade solo los que te den confianza.")}</p>
      </div>
      <button type="button" className="secondary-button" disabled={searching} aria-busy={searching}
        onClick={() => void load(true)}>
        <RefreshCw className={searching ? "spinning" : ""} size={16} />{t("Volver a buscar")}
      </button>
    </div>
    <details className="catalog-help">
      <summary>{t("¿Quieres que tu mod salga aquí?")}</summary>
      <div>
        <p>{t("Añade a tu repositorio de GitHub la etiqueta moogle-workshop y la de su juego.")}</p>
        <p>{t("Etiquetas de los juegos: {tags}.", { tags: gameTags })}</p>
        <p>{t("Con un mod.yml se puede añadir desde aquí; sin él, sale con un enlace a su página. Con un icon.png tendrá imagen.")}</p>
      </div>
    </details>

    {mods ? <>
      <div className="source-input-row catalog-search">
        <label>
          <Search size={18} aria-hidden="true" />
          <span className="sr-only">{t("Buscar en el catálogo")}</span>
          <input type="search" value={filters.query} maxLength={256} spellCheck={false} autoComplete="off"
            placeholder={t("Buscar por nombre, autor o descripción…")}
            onChange={(event) => onFilters({ ...filters, query: event.target.value })} />
        </label>
        <div className="game-filter" role="group" aria-label={t("Orden")}>
          {([["recent", t("Recientes")], ["popular", t("Populares")]] as const).map(([order, label]) =>
            <button type="button" key={order} aria-pressed={filters.order === order}
              onClick={() => onFilters({ ...filters, order })}>{label}</button>)}
        </div>
      </div>
      <div className="game-filter" role="group" aria-label={t("Filtrar por juego")}>
        <button type="button" aria-pressed={filters.game === "all"} onClick={() => onFilters({ ...filters, game: "all" })}>
          {t("Todos los juegos")} <small>{mods.length}</small>
        </button>
        {catalogGames.map((game) => {
          const count = mods.filter((mod) => mod.games.includes(game)).length;
          return (count > 0 || filters.game === game) && <button type="button" key={game} title={gameLabels[game]}
            aria-pressed={filters.game === game} onClick={() => onFilters({ ...filters, game })}>
            {shortGameLabels[game]} <small>{count}</small>
          </button>;
        })}
      </div>
      {failure}
      {shown.length > 0
        ? <div className="catalog-grid">
            {shown.map((mod) => <VisibleCard key={mod.repository} mod={mod} owned={isInLibrary(mod, library)} busy={busy}
              onAdd={() => onAdd(mod.repository)}
              onOpen={() => { openCatalogMod(mod.repository).catch((reason: unknown) => setError(String(reason))); }} />)}
          </div>
        : <div className="empty-state">
            <Search size={34} aria-hidden="true" />
            <strong>{t("No hay mods con esa búsqueda")}</strong>
            <p>{t("Prueba con otro nombre o elige otro juego.")}</p>
          </div>}
      {!catalog.complete && <p className="source-hint">{t("GitHub tiene más mods de los que se pueden mostrar aquí.")}</p>}
    </> : searching
      ? <div className="empty-state" role="status">
          <RefreshCw className="spinning" size={34} aria-hidden="true" />
          <strong>{t("Buscando mods en GitHub…")}</strong>
        </div>
      : <div className="empty-state">
          <strong>{t("No se ha podido cargar el catálogo")}</strong>
          {failure}
          <div className="heading-actions">
            <button type="button" className="primary-button" onClick={() => void load(false)}>{t("Reintentar")}</button>
          </div>
        </div>}
  </section>;
}
