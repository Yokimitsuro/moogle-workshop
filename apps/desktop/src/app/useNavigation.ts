import { useCallback, useState } from "react";
import { catalogGame, defaultCatalogFilters } from "../features/catalog/catalogFilters";
import type { LibraryCollection } from "../features/library/libraryGames";
import { folderModKey } from "../features/profiles/folderMods";
import { defaultToolFilters } from "../features/tools/toolList";
import { searchTargetKey, type SearchTarget } from "../features/search/localSearch";
import { parseActiveView, type ActiveView } from "./navigation";

/** The open page and what is selected in each one. */
export function useNavigation() {
  const [activeView, setActiveView] = useState<ActiveView>(() =>
    parseActiveView(new URLSearchParams(window.location.search).get("preview-view")));
  const [collection, setCollection] = useState<LibraryCollection>("all");
  const [catalogFilters, setCatalogFilters] = useState(defaultCatalogFilters);
  const [toolFilters, setToolFilters] = useState(defaultToolFilters);
  const [selectedGame, setSelectedGame] = useState("all");
  const [onlyFavoriteMods, setOnlyFavoriteMods] = useState(false);
  const [focusedMod, setFocusedMod] = useState<string | null>(null);
  const [choosingProfileGame, setChoosingProfileGame] = useState(false);

  const openView = useCallback((view: ActiveView) => {
    setActiveView(view);
    setChoosingProfileGame(false);
    // A new mod, or the one of a search, must be in the list.
    setOnlyFavoriteMods(false);
    requestAnimationFrame(() => {
      document.querySelector<HTMLElement>(".content")?.scrollTo({ top: 0 });
      document.querySelector<HTMLElement>(".page-view")?.focus({ preventScroll: true });
    });
  }, []);

  function openLibrary(next: LibraryCollection = "all") {
    setCollection(next);
    openView("library");
  }

  function openMods(gameId: string) {
    setSelectedGame(gameId);
    openView("mods");
  }

  function openProfiles(gameId: string) {
    setSelectedGame(gameId);
    openView("profiles");
  }

  /** Shows the mods of one game; "all" keeps the last search. */
  function openCatalog(gameId: string) {
    if (gameId !== "all") setCatalogFilters({ ...defaultCatalogFilters, game: catalogGame(gameId) });
    openView("catalog");
  }

  /** Where Back leads when nothing else is open. */
  function goHome() {
    setActiveView("library");
    requestAnimationFrame(() => {
      document.querySelector<HTMLButtonElement>("[data-controller-home]")?.focus();
      document.querySelector<HTMLElement>(".content")?.scrollTo({ top: 0 });
    });
  }

  function openSearchResult(target: SearchTarget) {
    if (target.kind === "game") {
      openLibrary(target.productId);
    } else if (target.kind === "mod") {
      setFocusedMod(target.modId + "@" + target.version);
      openMods("all");
    } else if (target.kind === "folder-mod") {
      setFocusedMod(folderModKey(target.folder));
      openMods("all");
    } else {
      openProfiles(target.gameId ?? "all");
    }
    requestAnimationFrame(() => {
      const element = Array.from(document.querySelectorAll<HTMLElement>("[data-search-target]"))
        .find((item) => item.dataset.searchTarget === searchTargetKey(target));
      const focus = element?.querySelector<HTMLElement>("button:not([disabled])") ?? element;
      focus?.focus({ preventScroll: true });
      element?.scrollIntoView({ block: "center", inline: "nearest" });
    });
  }

  return {
    activeView,
    openView,
    openLibrary,
    openMods,
    openProfiles,
    openCatalog,
    goHome,
    openSearchResult,
    collection,
    setCollection,
    catalogFilters,
    setCatalogFilters,
    toolFilters,
    setToolFilters,
    selectedGame,
    setSelectedGame,
    onlyFavoriteMods,
    setOnlyFavoriteMods,
    focusedMod,
    setFocusedMod,
    choosingProfileGame,
    setChoosingProfileGame,
  };
}
