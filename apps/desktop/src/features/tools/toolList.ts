import type { InstalledTool, ListedRepository } from "../../types";
import { putFirst } from "../../shared/favorites";
import { defaultRepositoryFilters, filterCatalog, type RepositoryFilters } from "../catalog/catalogFilters";

export interface ToolFilters extends RepositoryFilters {
  owned: "all" | "installed" | "missing" | "favorites";
}

export const defaultToolFilters: ToolFilters = { ...defaultRepositoryFilters, owned: "all" };

export interface Tool extends ListedRepository {
  installed: InstalledTool | null;
}

/** On GitHub the capital letters of a name do not matter. */
export const toolKey = (repository: string) => repository.toLowerCase();

export const isSameRepository = (left: string, right: string) => toolKey(left) === toolKey(right);

/** The tools of the list, and the installed ones that are not there, for example without internet. */
export function mergeTools(listed: ListedRepository[], installed: InstalledTool[]): Tool[] {
  const known = listed.map((tool) => ({
    ...tool, installed: installed.find((item) => isSameRepository(item.repository, tool.repository)) ?? null,
  }));
  const others = installed
    .filter((item) => !listed.some((tool) => isSameRepository(item.repository, tool.repository)))
    .map((item) => ({
      repository: item.repository, description: item.description, games: item.games,
      stars: 0, updatedAt: null, installed: item,
    }));
  return [...known, ...others];
}

/** Gets the `toolKey`. */
type IsFavorite = (key: string) => boolean;

function isShown(tool: Tool, owned: ToolFilters["owned"], isFavorite: IsFavorite): boolean {
  switch (owned) {
    case "all": return true;
    case "installed": return tool.installed !== null;
    case "missing": return tool.installed === null;
    case "favorites": return isFavorite(toolKey(tool.repository));
  }
}

/** The numbers of the games follow the other choice, so they never promise more than they show. */
export function ownedTools(tools: Tool[], { owned }: Pick<ToolFilters, "owned">, isFavorite: IsFavorite): Tool[] {
  return tools.filter((tool) => isShown(tool, owned, isFavorite));
}

/** The favorites are first, and then the installed ones. */
export function filterTools(tools: Tool[], filters: ToolFilters, isFavorite: IsFavorite): Tool[] {
  const found = filterCatalog(ownedTools(tools, filters, isFavorite), filters, (tool) => tool.installed?.title ?? "");
  return putFirst(putFirst(found, (tool) => tool.installed !== null), (tool) => isFavorite(toolKey(tool.repository)));
}
