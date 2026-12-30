import type { InstalledTool, ListedRepository } from "../../types";
import { defaultRepositoryFilters, filterCatalog, type RepositoryFilters } from "../catalog/catalogFilters";

export interface ToolFilters extends RepositoryFilters {
  owned: "all" | "installed" | "missing";
}

export const defaultToolFilters: ToolFilters = { ...defaultRepositoryFilters, owned: "all" };

export interface Tool extends ListedRepository {
  installed: InstalledTool | null;
}

export const isSameRepository = (left: string, right: string) => left.toLowerCase() === right.toLowerCase();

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

function isShown(tool: Tool, owned: ToolFilters["owned"]): boolean {
  return owned === "all" || (tool.installed !== null) === (owned === "installed");
}

/** The numbers of the games follow the other choice, so they never promise more than they show. */
export function ownedTools(tools: Tool[], { owned }: Pick<ToolFilters, "owned">): Tool[] {
  return tools.filter((tool) => isShown(tool, owned));
}

export function filterTools(tools: Tool[], filters: ToolFilters): Tool[] {
  return filterCatalog(ownedTools(tools, filters), filters, (tool) => tool.installed?.title ?? "");
}
