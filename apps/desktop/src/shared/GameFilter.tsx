import type { ReactNode } from "react";
import { t } from "../i18n";
import { gameLabels, shortGameLabels } from "./gameLabels";
import type { ProductSlot } from "../types";

export function GameFilter({
  products, extraGames = [], gameIds, selected, onChange, allowAll = true, disabled = false, children,
}: {
  products: ProductSlot[];
  extraGames?: string[];
  gameIds?: string[];
  selected: string;
  onChange: (gameId: string) => void;
  allowAll?: boolean;
  disabled?: boolean;
  /** Another filter, before the games. */
  children?: ReactNode;
}) {
  return (
    <div className="game-filter" role="group" aria-label={t("Filtrar por juego")}>
      {children}
      {allowAll && <button type="button" disabled={disabled} aria-pressed={selected === "all"} onClick={() => onChange("all")}>
        {t("Todos los juegos")}
      </button>}
      {products.flatMap((product) => product.games
        .filter((gameId) => !gameIds || gameIds.includes(gameId))
        .map((gameId) => (
        <button
          type="button"
          key={gameId}
          disabled={disabled}
          aria-pressed={selected === gameId}
          title={gameLabels[gameId] ?? gameId}
          aria-label={gameLabels[gameId] ?? gameId}
          onClick={() => onChange(gameId)}
        >
          {shortGameLabels[gameId] ?? gameId}
        </button>
      )))}
      {extraGames.filter((gameId) => !gameIds || gameIds.includes(gameId)).map((gameId) => (
        <button type="button" key={gameId} disabled={disabled}
          aria-pressed={selected === gameId} title={gameLabels[gameId] ?? gameId}
          aria-label={gameLabels[gameId] ?? gameId} onClick={() => onChange(gameId)}>
          {shortGameLabels[gameId] ?? gameId}
        </button>
      ))}
    </div>
  );
}
