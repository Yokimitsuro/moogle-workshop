import { getModCatalog, openNexusMods } from "../../api/catalog";
import { t } from "../../i18n";
import type { CatalogMod, ModSummary } from "../../types";
import { gameTags, type CatalogFilters } from "./catalogFilters";
import { GitHubCatalog } from "./GitHubCatalog";
import { NexusCatalog } from "./NexusCatalog";
import { RefreshButton } from "./RepositorySearch";
import { useRepositoryList } from "./useRepositoryList";

export function ModCatalog({ library, busy, filters, onFilters, onAdd, onAddFile, onError }: {
  library: ModSummary[];
  busy: boolean;
  filters: CatalogFilters;
  onFilters: (filters: CatalogFilters) => void;
  onAdd: (mod: CatalogMod) => void;
  onAddFile: () => void;
  onError: (error: string) => void;
}) {
  const catalog = useRepositoryList(getModCatalog);
  const inNexus = filters.source === "nexus";

  return <section id="catalog">
    <div className="section-heading">
      <div>
        <h1>{t("Catálogo")}</h1>
        <p>{inNexus
          ? t("Mods que la comunidad publica en Nexus Mods. Se abren en tu navegador.")
          : t("Mods que la comunidad publica en GitHub. Moogle Workshop no los revisa: añade solo los que te den confianza.")}</p>
      </div>
      {!inNexus && <RefreshButton searching={catalog.searching} onRefresh={() => void catalog.load(true)} />}
    </div>
    <div className="game-filter" role="group" aria-label={t("Dónde buscar")}>
      {([["github", "GitHub"], ["nexus", "Nexus Mods"]] as const).map(([source, name]) =>
        <button type="button" key={source} aria-pressed={filters.source === source}
          onClick={() => onFilters({ ...filters, source })}>{name}</button>)}
    </div>
    {inNexus
      ? <NexusCatalog query={filters.query} onQuery={(query) => onFilters({ ...filters, query })} onAddFile={onAddFile}
          onOpen={(game) => {
            openNexusMods(game, filters.query).catch((reason: unknown) => onError(String(reason)));
          }} />
      : <>
        <details className="catalog-help">
          <summary>{t("¿Quieres que tu mod salga aquí?")}</summary>
          <div>
            <p>{t("Añade a tu repositorio de GitHub la etiqueta moogle-workshop y la de su juego.")}</p>
            <p>{t("Etiquetas de los juegos: {tags}.", { tags: gameTags })}</p>
            <p>{t("Con un mod.yml se puede añadir desde aquí; sin él, sale con un enlace a su página. Con un icon.png tendrá imagen.")}</p>
          </div>
        </details>
        <GitHubCatalog catalog={catalog} library={library} busy={busy} filters={filters} onFilters={onFilters} onAdd={onAdd} />
      </>}
  </section>;
}
