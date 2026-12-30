import { Boxes, ShieldCheck } from "lucide-react";
import { t } from "../../i18n";
import { formatBytes } from "../../shared/formatBytes";
import { gameLabels } from "../../shared/gameLabels";
import type { ExternalDownloadResponse } from "../../types";
import { ImportedProfile, type ImportedMod } from "./ImportedProfile";

export function SourceResult({ download, imported, onShowMods }: {
  download: ExternalDownloadResponse;
  imported: ImportedMod[];
  onShowMods: () => void;
}) {
  return (
    <div className="quarantine-result" role="status">
      <ShieldCheck size={18} />
      <div>
        <strong>
          {download.state === "imported"
            ? t("Mod añadido a tu biblioteca")
            : t("Archivo guardado, sin instalar")}
        </strong>
        {imported.length > 0 && (
          <span>
            {t("Juegos:")} {[...new Set(imported.flatMap(({ mod }) => mod.variants.flatMap((variant) => variant.games)))]
              .map((game) => gameLabels[game] ?? game).join(", ")}
          </span>
        )}
        {imported.map((item) => <ImportedProfile key={item.mod.id} imported={item} />)}
        {download.importedDependencies.length > 0 && <span>
          {t("{count} dependencias importadas junto con este mod.", {
            count: download.importedDependencies.length,
          })}
        </span>}
        <details>
          <summary>{t("Detalles técnicos")}</summary>
          <p>{formatBytes(download.size)} · SHA-256 {download.sha256.slice(0, 12)}…</p>
          <p>{download.path}</p>
        </details>
      </div>
      {download.state === "imported" && <button type="button" className="secondary-button"
        onClick={onShowMods}>
        <Boxes size={16} />
        {t("Ver en Mis mods")}
      </button>}
    </div>
  );
}
