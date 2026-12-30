import { gameLabels } from "../../shared/gameLabels";
import type { CatalogMod, ListedRepository, ModSummary } from "../../types";

/** In the order of the series. Some only link to the page of each mod. */
export const catalogGames = [
  "kh1-final-mix",
  "kh-re-chain-of-memories",
  "kh2-final-mix",
  "kh-birth-by-sleep-final-mix",
  "kh-dream-drop-distance-hd",
  "kh-0.2-birth-by-sleep",
  "kh3-remind",
  "kh-358-2-days-port",
  "kh-coded",
  "kh-recoded",
  "kh-melody-of-memory",
  "kh-missing-link",
];

export const gameTags = "kh1, kh2, recom, bbs, kh3d, kh02, kh3, khmom, khdays, khcoded, khrecoded, khml";

export interface RepositoryFilters { game: string; query: string; order: "recent" | "popular" }
export interface CatalogFilters extends RepositoryFilters { source: "github" | "nexus" }
export const defaultRepositoryFilters: RepositoryFilters = { game: "all", query: "", order: "recent" };
export const defaultCatalogFilters: CatalogFilters = { ...defaultRepositoryFilters, source: "github" };

/** The mods of 358/2 Days are listed together. Some are only for its PC version. */
export function catalogGame(gameId: string): string {
  return gameId === "kh-358-2-days" ? "kh-358-2-days-port" : gameId;
}

/** Repository names use dashes and underscores where a title has spaces. */
export function catalogTitle(repository: string): string {
  const name = repository.slice(repository.indexOf("/") + 1);
  return name.replace(/[-_]+/g, " ").trim() || name;
}

export function catalogOwner(repository: string): string {
  return repository.slice(0, repository.indexOf("/"));
}

function plain(text: string): string {
  return text.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
}

export function filterCatalog<Item extends ListedRepository>(
  listed: Item[], { game, query, order }: RepositoryFilters, extraText: (item: Item) => string = () => "",
): Item[] {
  const words = plain(query).split(/\s+/).filter(Boolean);
  const recent = (a: Item, b: Item) => (b.updatedAt ?? "").localeCompare(a.updatedAt ?? "");
  return listed
    .filter((mod) => game === "all" || mod.games.includes(game))
    .filter((mod) => {
      const text = plain([mod.repository, catalogTitle(mod.repository), mod.description ?? "", extraText(mod)].join(" "));
      return words.every((word) => text.includes(word));
    })
    .sort((a, b) => (order === "popular" ? b.stars - a.stars : 0) || recent(a, b)
      || a.repository.localeCompare(b.repository));
}

export function isInLibrary(mod: CatalogMod, library: Pick<ModSummary, "id">[]): boolean {
  return library.some(({ id }) => id.startsWith(mod.packageId + ".")
    && Object.hasOwn(gameLabels, id.slice(mod.packageId.length + 1)));
}
