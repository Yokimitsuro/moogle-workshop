import { useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ExternalLink } from "lucide-react";
import { t } from "../../i18n";
import type { ModSummary } from "../../types";
import { gamesOfMod } from "./gameScope";
import { ModArtwork } from "./ModArtwork";
import { ModFiles } from "./ModFiles";
import { ModGameBadges } from "./ModGameBadges";
import { RasterImage } from "./RasterImage";
import { useModPresentation } from "./useModPresentation";

export function ModDetailPanel({ mod }: { mod: ModSummary | undefined }) {
  const { data, loading, failed } = useModPresentation(mod, true);
  const [technicalOpen, setTechnicalOpen] = useState(false);
  const [sourceFailed, setSourceFailed] = useState(false);
  const openingSource = useRef(false);
  if (!mod) return null;
  async function openRepository() {
    if (!mod || openingSource.current) return;
    openingSource.current = true;
    setSourceFailed(false);
    try { await invoke("open_mod_repository", { modId: mod.id, version: mod.version }); }
    catch { setSourceFailed(true); }
    finally { openingSource.current = false; }
  }
  return <aside className="mod-detail-panel" aria-label={t("Ficha del mod")}>
    <header>
      <ModArtwork source={data.icon} />
      <div><h3>{mod.name}</h3><p>{mod.authors.join(", ")}</p></div>
    </header>
    <ModGameBadges games={gamesOfMod(mod)} />
    {loading ? <p role="status">{t("Cargando ficha…")}</p>
      : <p className="mod-description">{failed ? t("No se pudo leer la ficha del paquete.") : data.description || t("Este mod no incluye descripción.")}</p>}
    {data.repositoryUrl && <div className="mod-source">
      <span>{t("Repositorio de origen")}</span>
      <a href={data.repositoryUrl} target="_blank" rel="noopener noreferrer"
        onClick={(event) => { event.preventDefault(); void openRepository(); }}>
        <ExternalLink size={15} aria-hidden="true" />{data.repositoryUrl}
      </a>
      {sourceFailed && <p role="alert">{t("No se pudo abrir el repositorio.")}</p>}
    </div>}
    {data.previews.length > 0 && <div className="mod-preview-gallery">
      {data.previews.map((source, index) => <RasterImage key={index} source={source} alt={t("Vista previa de {name}", { name: mod.name })} />)}
    </div>}
    <details className="mod-technical-details" onToggle={(event) => setTechnicalOpen(event.currentTarget.open)}>
      <summary>{t("Detalles técnicos")}</summary>
      <p>{t("Versión")}: {mod.version}</p>
      {technicalOpen && <ModFiles mod={mod} />}
    </details>
  </aside>;
}
