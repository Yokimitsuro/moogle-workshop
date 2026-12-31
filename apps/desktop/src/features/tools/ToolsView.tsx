import { Heart, Search } from "lucide-react";
import { useMemo, useState } from "react";
import { openRepository } from "../../api/github";
import { getToolCatalog, getToolDetails } from "../../api/tools";
import { artworkThumbnail } from "../../shared/artworkThumbnail";
import { FavoriteButton } from "../../shared/FavoriteButton";
import { useFavorites } from "../../shared/favorites";
import { explainError } from "../../shared/nativeErrors";
import { t } from "../../i18n";
import type { ToolDetails } from "../../types";
import { gameTags } from "../catalog/catalogFilters";
import { repositoryDetails } from "../catalog/repositoryDetails";
import { ListPlaceholder, RefreshButton, RepositorySearch } from "../catalog/RepositorySearch";
import { useRepositoryList } from "../catalog/useRepositoryList";
import { ToolCard, toolTitle } from "./ToolCard";
import { ToolDialog, type ToolQuestion } from "./ToolDialog";
import { filterTools, isSameRepository, mergeTools, ownedTools, toolKey, type Tool, type ToolFilters } from "./toolList";
import type { Tools } from "./useTools";

const GUIDE = "https://github.com/Yokimitsuro/moogle-workshop/blob/main/docs/making-tools.md";

// Without an answer it can be installed: doing it explains the problem.
const { useDetails } = repositoryDetails<ToolDetails>(async (repository) => {
  const details = await getToolDetails(repository);
  return { ...details, icon: await artworkThumbnail(details.icon) };
}, { icon: null, title: null, description: null, availability: "installable", problem: null });

function VisibleCard({ tool, tools, onAsk }: {
  tool: Tool; tools: Tools; onAsk: (question: ToolQuestion) => void;
}) {
  const { repository } = tool;
  const { artwork, details } = useDetails(repository);
  const favorites = useFavorites("tools");
  const title = toolTitle(tool, details);
  const ask = (kind: ToolQuestion["kind"]) => () => onAsk({ kind, repository, title });
  return <ToolCard tool={tool} details={details} artwork={artwork} busy={tools.busy}
    favorite={<FavoriteButton name={title} marked={favorites.isFavorite(toolKey(repository))}
      onToggle={() => favorites.toggle(toolKey(repository))} />}
    outdated={tools.outdated.some((other) => isSameRepository(other, repository))}
    working={tools.working !== null && isSameRepository(tools.working, repository)}
    onInstall={ask("install")} onRemove={ask("remove")}
    onUpdate={() => void tools.install(repository)}
    onOpen={() => tools.open(repository)}
    onOpenFolder={() => tools.openFolder(repository)}
    onOpenPage={() => { openRepository(repository).catch(tools.report); }} />;
}

/** The programs to make mods: the ones of GitHub, and the ones that are installed. */
export function ToolsView({ tools, filters, onFilters }: {
  tools: Tools;
  filters: ToolFilters;
  onFilters: (filters: ToolFilters) => void;
}) {
  const { list, searching, error, load } = useRepositoryList(getToolCatalog);
  const [question, setQuestion] = useState<ToolQuestion | null>(null);
  const all = useMemo(() => mergeTools(list?.tools ?? [], tools.installed), [list, tools.installed]);
  const { isFavorite } = useFavorites("tools");
  const owned = ownedTools(all, filters, isFavorite);
  const shown = filterTools(all, filters, isFavorite);
  const noFavorites = filters.owned === "favorites" && owned.length === 0;
  const choices = [
    ["all", t("Todas")], ["favorites", t("Favoritas")], ["installed", t("Instaladas")], ["missing", t("No instaladas")],
  ] as const;

  return <section id="tools">
    <div className="section-heading">
      <div>
        <h1>{t("Herramientas")}</h1>
        <p>{t("Programas de la comunidad para crear mods. Moogle Workshop no los revisa: instala solo los que te den confianza.")}</p>
      </div>
      <RefreshButton searching={searching} onRefresh={() => void load(true)} />
    </div>
    <details className="catalog-help">
      <summary>{t("¿Quieres que tu herramienta salga aquí?")}</summary>
      <div>
        <p>{t("Añade a tu repositorio de GitHub la etiqueta moogle-workshop-tool y la de cada juego.")}</p>
        <p>{t("Etiquetas de los juegos: {tags}.", { tags: gameTags })}</p>
        <p>{t("Con un tool.yml se puede instalar desde aquí; sin él, sale con un enlace a su página. Con un icon.png tendrá imagen.")}</p>
        <pre>{"title: BBS Model Editor\ndescription: …\nwindows:\n  download: BbsEditor-*.zip\n  open: BbsEditor.exe"}</pre>
        <p>{t("En download va el nombre del archivo de tu última versión, con * en la parte que cambia. En open, el programa que hay dentro.")}</p>
        <p><a href={GUIDE} target="_blank" rel="noopener noreferrer">{t("Más ejemplos en la guía (en inglés)")}</a></p>
      </div>
    </details>

    {list || tools.installed.length > 0 ? <>
      <div className="game-filter tool-owned" role="group" aria-label={t("Mostrar")}>
        {choices.map(([value, name]) => <button type="button" key={value} aria-pressed={filters.owned === value}
          onClick={() => onFilters({ ...filters, owned: value })}>
          {value === "favorites" && <Heart size={14} aria-hidden="true" />}
          {name} <small>{ownedTools(all, { owned: value }, isFavorite).length}</small>
        </button>)}
      </div>
      <RepositorySearch label={t("Buscar herramientas")} listed={owned} filters={filters} onFilters={onFilters} />
      {error && <p className="source-error" role="alert">{explainError(error)}</p>}
      {shown.length > 0
        ? <div className="catalog-grid">
            {shown.map((tool) => <VisibleCard key={tool.repository} tool={tool} tools={tools} onAsk={setQuestion} />)}
          </div>
        : noFavorites ? <div className="empty-state">
            <Heart size={34} aria-hidden="true" />
            <strong>{t("Aún no tienes herramientas favoritas")}</strong>
            <p>{t("Pulsa el corazón de una herramienta para tenerla siempre a mano.")}</p>
          </div>
        : <div className="empty-state">
            <Search size={34} aria-hidden="true" />
            <strong>{all.length > 0 ? t("No hay herramientas con esa búsqueda") : t("Todavía no hay herramientas")}</strong>
            <p>{all.length > 0 ? t("Prueba con otro nombre o elige otro juego.") : t("Saldrán aquí cuando sus autores las publiquen.")}</p>
          </div>}
      {list && !list.complete && <p className="source-hint">{t("GitHub tiene más herramientas de las que se pueden mostrar aquí.")}</p>}
    </> : <ListPlaceholder searching={searching} error={error} onRetry={() => void load(false)}
      waiting={t("Buscando herramientas en GitHub…")} failed={t("No se han podido buscar las herramientas")} />}

    {question && <ToolDialog question={question} onClose={() => setQuestion(null)} onAccept={() => {
      setQuestion(null);
      void (question.kind === "install" ? tools.install(question.repository) : tools.remove(question.repository));
    }} />}
  </section>;
}
