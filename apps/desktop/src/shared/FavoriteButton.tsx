import { Heart } from "lucide-react";
import { t } from "../i18n";

export function FavoriteButton({ name, marked, onToggle }: { name: string; marked: boolean; onToggle: () => void }) {
  return <button type="button" className="icon-button favorite-button" aria-pressed={marked} onClick={onToggle}
    aria-label={t("Favorito: {name}", { name })} title={marked ? t("Quitar de favoritos") : t("Marcar como favorito")}>
    <Heart size={17} fill={marked ? "currentColor" : "none"} />
  </button>;
}
