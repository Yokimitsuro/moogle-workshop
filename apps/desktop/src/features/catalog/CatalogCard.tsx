import { Check, ExternalLink, FileArchive, Plus, Star } from "lucide-react";
import type { ReactNode, Ref } from "react";
import { gameLabels } from "../../shared/gameLabels";
import { currentLocale, t } from "../../i18n";
import { RasterImage } from "../mods/RasterImage";
import { gameStyle } from "../themes/themes";
import type { CatalogDetails, CatalogMod, ListedRepository } from "../../types";
import { catalogOwner, catalogTitle } from "./catalogFilters";

/** What every repository shows: the picture, the author, the games and its numbers. */
export function RepositoryCard({ repository, title, description, icon, artwork, corner, note, numbers = true, children }: {
  repository: ListedRepository;
  title: string;
  description: string | null;
  icon: string | null | undefined;
  artwork?: Ref<HTMLDivElement> | undefined;
  /** Next to the title. */
  corner?: ReactNode;
  note?: ReactNode;
  /** The stars and the date. */
  numbers?: boolean;
  /** The buttons. */
  children: ReactNode;
}) {
  const updated = repository.updatedAt && new Date(repository.updatedAt);
  return <article className="catalog-card">
    <header>
      <div className="mod-artwork" ref={artwork}>
        {icon ? <RasterImage source={icon} alt="" /> : <FileArchive aria-hidden="true" size={23} />}
      </div>
      <div>
        <strong className="mod-title">{title}</strong>
        <small>{catalogOwner(repository.repository)}</small>
      </div>
      {corner}
    </header>
    <div className="mod-game-badges">
      {repository.games.map((game) => <span key={game} style={gameStyle(game)}>{gameLabels[game] ?? game}</span>)}
    </div>
    {description && <p title={description}>{description}</p>}
    {note && <small className="catalog-note">{note}</small>}
    <footer>
      {numbers && <small>
        {repository.stars > 0 && <span title={t("Estrellas en GitHub")}><Star size={13} aria-hidden="true" /> {repository.stars}</span>}
        {updated && !Number.isNaN(updated.getTime()) && <span title={t("Última actualización")}>
          {new Intl.DateTimeFormat(currentLocale(), { dateStyle: "medium" }).format(updated)}</span>}
      </small>}
      {children}
    </footer>
  </article>;
}

/** With a name when it is the only thing to do. */
export function GitHubButton({ title, alone, onOpen }: { title: string; alone: boolean; onOpen: () => void }) {
  return <button type="button" className={alone ? "secondary-button" : "icon-button"} onClick={onOpen}
    aria-label={t("Ver {name} en GitHub", { name: title })} title={alone ? undefined : t("Ver en GitHub")}>
    <ExternalLink size={alone ? 15 : 16} />{alone && t("Ver en GitHub")}
  </button>;
}

export function CatalogCard({ mod, details, artwork, owned, busy, onAdd, onOpen }: {
  mod: CatalogMod; details: CatalogDetails | null; artwork?: Ref<HTMLDivElement>;
  owned: boolean; busy: boolean; onAdd: () => void; onOpen: () => void;
}) {
  const linkOnly = !owned && (mod.linkOnly || details?.importable === false);
  const title = catalogTitle(mod.repository);
  return <RepositoryCard repository={mod} title={title} description={mod.description} icon={details?.icon} artwork={artwork}
    note={linkOnly && t("Se instala siguiendo las instrucciones de su página.")}>
    <GitHubButton title={title} alone={linkOnly} onOpen={onOpen} />
    {owned && <span className="catalog-owned"><Check size={15} aria-hidden="true" />{t("Ya lo tienes")}</span>}
    {!owned && !linkOnly && <button type="button" className="secondary-button" disabled={busy || !details} onClick={onAdd}
      aria-label={t("Añadir {name}", { name: title })}>
      <Plus size={15} />{t("Añadir")}
    </button>}
  </RepositoryCard>;
}
