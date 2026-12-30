import { Check, Download, FolderOpen, Play, RefreshCw, Trash2 } from "lucide-react";
import type { ReactNode, Ref } from "react";
import { t } from "../../i18n";
import type { ToolDetails } from "../../types";
import { GitHubButton, RepositoryCard } from "../catalog/CatalogCard";
import { catalogTitle } from "../catalog/catalogFilters";
import type { Tool } from "./toolList";

interface ToolActions {
  onInstall: () => void;
  onUpdate: () => void;
  onRemove: () => void;
  onOpen: () => void;
  onOpenFolder: () => void;
  onOpenPage: () => void;
}

export function toolTitle(tool: Tool, details: ToolDetails | null): string {
  return tool.installed?.title ?? details?.title ?? catalogTitle(tool.repository);
}

export function ToolCard({ tool, details, artwork, favorite, outdated, working, busy, ...actions }: ToolActions & {
  tool: Tool; details: ToolDetails | null; artwork?: Ref<HTMLDivElement>;
  /** The button to mark it. */
  favorite?: ReactNode;
  outdated: boolean; working: boolean; busy: boolean;
}) {
  const { installed } = tool;
  const title = toolTitle(tool, details);
  const card = {
    repository: tool, title, artwork, corner: favorite, icon: installed?.icon ?? details?.icon,
    description: installed?.description ?? details?.description ?? tool.description,
  };
  const page = (alone: boolean) => <GitHubButton title={title} alone={alone} onOpen={actions.onOpenPage} />;

  if (installed) return <RepositoryCard {...card} numbers={false}
    note={outdated ? <span className="card-update">
      {t("Hay una versión nueva.")}
      <button type="button" className="secondary-button" disabled={busy} onClick={actions.onUpdate}
        aria-label={t("Actualizar {name}", { name: title })}>
        <RefreshCw className={working ? "spinning" : ""} size={15} />{t("Actualizar")}
      </button>
    </span> : <span className="card-installed">
      <Check size={14} aria-hidden="true" /><strong>{t("Instalada")}</strong>
      {t("Versión {version}", { version: installed.version.replace(/^v(?=\d)/i, "") })}
    </span>}>
    <span className="tool-tasks">
      {page(false)}
      {installed.opens && <button type="button" className="icon-button" onClick={actions.onOpenFolder}
        aria-label={t("Abrir la carpeta de {name}", { name: title })} title={t("Abrir carpeta")}>
        <FolderOpen size={16} />
      </button>}
      <button type="button" className="icon-button" disabled={busy} onClick={actions.onRemove}
        aria-label={t("Desinstalar {name}", { name: title })} title={t("Desinstalar")}>
        <Trash2 size={16} />
      </button>
    </span>
    <button type="button" className="play-button" disabled={working}
      onClick={installed.opens ? actions.onOpen : actions.onOpenFolder}
      aria-label={t("Abrir {name}", { name: title })}>
      {installed.opens ? <Play size={15} fill="currentColor" /> : <FolderOpen size={15} />}{t("Abrir")}
    </button>
  </RepositoryCard>;

  const notes = {
    installable: null,
    page: t("Se instala siguiendo las instrucciones de su página."),
    otherSystem: t("No está para tu sistema. Mira en su página."),
    damaged: t("Su tool.yml tiene un error. Mira en su página."),
  };
  const linkOnly = details !== null && details.availability !== "installable";
  return <RepositoryCard {...card}
    note={details && notes[details.availability] && <span title={details.problem ?? undefined}>{notes[details.availability]}</span>}>
    {page(linkOnly)}
    {!linkOnly && <button type="button" className="secondary-button" disabled={busy || !details} onClick={actions.onInstall}
      aria-label={t("Instalar {name}", { name: title })}>
      {working ? <RefreshCw className="spinning" size={15} /> : <Download size={15} />}{t("Instalar")}
    </button>}
  </RepositoryCard>;
}
