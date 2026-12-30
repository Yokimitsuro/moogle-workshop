import { Search } from "lucide-react";
import { useMemo } from "react";
import { getCatalogDetails } from "../../api/catalog";
import { openRepository } from "../../api/github";
import { artworkThumbnail } from "../../shared/artworkThumbnail";
import { explainError } from "../../shared/nativeErrors";
import { t } from "../../i18n";
import type { Catalog, CatalogDetails, CatalogMod, ModSummary } from "../../types";
import { CatalogCard } from "./CatalogCard";
import { filterCatalog, isInLibrary, type CatalogFilters } from "./catalogFilters";
import { repositoryDetails } from "./repositoryDetails";
import { ListPlaceholder, RepositorySearch } from "./RepositorySearch";
import type { useRepositoryList } from "./useRepositoryList";

// Without an answer the mod can be added: doing it explains the problem.
const { useDetails } = repositoryDetails<CatalogDetails>(async (repository) => {
  const { icon, importable } = await getCatalogDetails(repository);
  return { icon: await artworkThumbnail(icon), importable };
}, { icon: null, importable: true });

function VisibleCard(props: Omit<Parameters<typeof CatalogCard>[0], "details" | "artwork">) {
  return <CatalogCard {...props} {...useDetails(props.mod.repository)} />;
}

/** The mods that are on GitHub. They are added from here. */
export function GitHubCatalog({ catalog, library, busy, filters, onFilters, onAdd }: {
  catalog: ReturnType<typeof useRepositoryList<Catalog>>;
  library: ModSummary[];
  busy: boolean;
  filters: CatalogFilters;
  onFilters: (filters: CatalogFilters) => void;
  onAdd: (mod: CatalogMod) => void;
}) {
  const { list, searching, error, setError, load } = catalog;
  const mods = list?.mods;
  const shown = useMemo(() => filterCatalog(mods ?? [], filters), [mods, filters]);

  if (!list || !mods) return <ListPlaceholder searching={searching} error={error} onRetry={() => void load(false)}
    waiting={t("Buscando mods en GitHub…")} failed={t("No se ha podido cargar el catálogo")} />;
  return <>
    <RepositorySearch label={t("Buscar en el catálogo")} listed={mods} filters={filters} onFilters={onFilters} />
    {error && <p className="source-error" role="alert">{explainError(error)}</p>}
    {shown.length > 0
      ? <div className="catalog-grid">
          {shown.map((mod) => <VisibleCard key={mod.repository} mod={mod} owned={isInLibrary(mod, library)} busy={busy}
            onAdd={() => onAdd(mod)}
            onOpen={() => { openRepository(mod.repository).catch((reason: unknown) => setError(String(reason))); }} />)}
        </div>
      : <div className="empty-state">
          <Search size={34} aria-hidden="true" />
          <strong>{t("No hay mods con esa búsqueda")}</strong>
          <p>{t("Prueba con otro nombre o elige otro juego.")}</p>
        </div>}
    {!list.complete && <p className="source-hint">{t("GitHub tiene más mods de los que se pueden mostrar aquí.")}</p>}
  </>;
}
