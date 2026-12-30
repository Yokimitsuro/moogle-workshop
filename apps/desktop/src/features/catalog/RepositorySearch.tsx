import { RefreshCw, Search } from "lucide-react";
import type { ReactNode } from "react";
import { gameLabels, shortGameLabels } from "../../shared/gameLabels";
import { explainError } from "../../shared/nativeErrors";
import { t } from "../../i18n";
import type { ListedRepository } from "../../types";
import { catalogGames, type RepositoryFilters } from "./catalogFilters";

export function SearchBox({ label, placeholder, value, onChange }: {
  label: string; placeholder: string; value: string; onChange: (text: string) => void;
}) {
  return <label>
    <Search size={18} aria-hidden="true" />
    <span className="sr-only">{label}</span>
    <input type="search" value={value} maxLength={256} spellCheck={false} autoComplete="off"
      placeholder={placeholder} onChange={(event) => onChange(event.target.value)} />
  </label>;
}

/** The text, the order and the game. The same for the mods and for the tools. */
export function RepositorySearch<Filters extends RepositoryFilters>({ label, listed, filters, onFilters }: {
  label: string;
  listed: Pick<ListedRepository, "games">[];
  filters: Filters;
  onFilters: (filters: Filters) => void;
}) {
  return <>
    <div className="source-input-row catalog-search">
      <SearchBox label={label} placeholder={t("Buscar por nombre, autor o descripción…")} value={filters.query}
        onChange={(query) => onFilters({ ...filters, query })} />
      <div className="game-filter" role="group" aria-label={t("Orden")}>
        {([["recent", t("Recientes")], ["popular", t("Populares")]] as const).map(([order, name]) =>
          <button type="button" key={order} aria-pressed={filters.order === order}
            onClick={() => onFilters({ ...filters, order })}>{name}</button>)}
      </div>
    </div>
    <div className="game-filter" role="group" aria-label={t("Filtrar por juego")}>
      <button type="button" aria-pressed={filters.game === "all"} onClick={() => onFilters({ ...filters, game: "all" })}>
        {t("Todos los juegos")} <small>{listed.length}</small>
      </button>
      {catalogGames.map((game) => {
        const count = listed.filter(({ games }) => games.includes(game)).length;
        return (count > 0 || filters.game === game) && <button type="button" key={game} title={gameLabels[game]}
          aria-pressed={filters.game === game} onClick={() => onFilters({ ...filters, game })}>
          {shortGameLabels[game]} <small>{count}</small>
        </button>;
      })}
    </div>
  </>;
}

export function RefreshButton({ searching, onRefresh }: { searching: boolean; onRefresh: () => void }) {
  return <button type="button" className="secondary-button" disabled={searching} aria-busy={searching} onClick={onRefresh}>
    <RefreshCw className={searching ? "spinning" : ""} size={16} />{t("Volver a buscar")}
  </button>;
}

/** While GitHub answers, and when it does not. */
export function ListPlaceholder({ searching, waiting, failed, error, onRetry }: {
  searching: boolean; waiting: string; failed: string; error: string | null; onRetry: () => void;
}): ReactNode {
  if (searching) return <div className="empty-state" role="status">
    <RefreshCw className="spinning" size={34} aria-hidden="true" />
    <strong>{waiting}</strong>
  </div>;
  return <div className="empty-state">
    <strong>{failed}</strong>
    {error && <p className="source-error" role="alert">{explainError(error)}</p>}
    <div className="heading-actions">
      <button type="button" className="primary-button" onClick={onRetry}>{t("Reintentar")}</button>
    </div>
  </div>;
}
