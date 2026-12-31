import { useEffect, useState } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { ModArtwork } from "../mods/ModArtwork";
import { RasterImage } from "../mods/RasterImage";
import { artworkThumbnail } from "../../shared/artworkThumbnail";
import { transferSize } from "../../shared/transferSize";
import type { RepositoryReview } from "../../types";
import { t } from "../../i18n";
import { chosenSize } from "./sourceOptions";
import "./repository-summary.css";

export function RepositoryModSummary({ review, options }: {
  review: RepositoryReview;
  /** The optional parts that are marked. */
  options: string[];
}) {
  const size = chosenSize(review, options);
  const [thumbnail, setThumbnail] = useState<{ source: string | null; icon: string | null } | null>(null);
  const [previewIndex, setPreviewIndex] = useState(0);
  const source = review.icon ?? null;
  useEffect(() => {
    let cancelled = false;
    void artworkThumbnail(source).then((icon) => {
      if (!cancelled) setThumbnail({ source, icon });
    });
    return () => { cancelled = true; };
  }, [source]);
  const previews = (review.previews ?? []).slice(0, 3);
  const index = Math.min(previewIndex, Math.max(0, previews.length - 1));
  return <section className={"repository-mod-summary" + (previews.length ? " has-preview" : "")}
    aria-label={t("Ficha del mod")}>
    <div className="repository-mod-copy">
      <header>
        <ModArtwork source={thumbnail?.source === source ? thumbnail.icon : null} />
        <div>
          <h3>{review.title}</h3>
          {review.author?.trim() && <p className="repository-mod-author">{review.author}</p>}
          {size > 0 && <p className="repository-mod-author">
            {t("Descarga: {size}", { size: transferSize(size) })}
          </p>}
        </div>
      </header>
      <div className="repository-mod-description" tabIndex={0}>
        <p>{review.description?.trim() || t("Este mod no incluye descripción.")}</p>
      </div>
      {review.dependencies.length > 0 && <div className="repository-dependencies">
        <strong>{t("Necesita estos mods")}</strong>
        <ul>
          {review.dependencies.map((dependency) => <li key={dependency.url}>
            <a href={dependency.url} target="_blank" rel="noopener noreferrer">
              {dependency.name}
            </a>
            {dependency.isInstalled && <small>{t("Ya lo tienes")}</small>}
          </li>)}
        </ul>
      </div>}
    </div>
    {previews.length > 0 && <figure className="repository-mod-preview">
      <RasterImage source={previews[index]} alt={t("Vista previa de {name}", { name: review.title })} />
      {previews.length > 1 && <figcaption>
        <button type="button" className="secondary-button" aria-label={t("Anteriores")}
          disabled={index === 0} onClick={() => setPreviewIndex(index - 1)}>
          <ChevronLeft size={17} aria-hidden="true" />
        </button>
        <span aria-live="polite">{index + 1} / {previews.length}</span>
        <button type="button" className="secondary-button" aria-label={t("Siguientes")}
          disabled={index + 1 >= previews.length} onClick={() => setPreviewIndex(index + 1)}>
          <ChevronRight size={17} aria-hidden="true" />
        </button>
      </figcaption>}
    </figure>}
  </section>;
}
