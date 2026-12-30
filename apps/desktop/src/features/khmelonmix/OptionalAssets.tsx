import { ExternalLink, HardDriveDownload } from "lucide-react";
import { openKhMelonMixAssetsDownload } from "../../api/khMelonMix";
import { t } from "../../i18n";

export function OptionalAssets({ installed, busy, onInstall }: {
  installed: boolean;
  busy: boolean;
  onInstall: () => void;
}) {
  return (
    <div className="tool-assets">
      <div><strong>{t("Mejoras opcionales de audio y vídeo")}</strong>
        <small>{installed ? t("Assets instalados") : t("Descarga la carpeta oficial; Moogle Workshop encontrará el ZIP o la carpeta en Descargas.")}</small></div>
      <button type="button" className="secondary-button" onClick={() => void openKhMelonMixAssetsDownload()}>
        <ExternalLink size={16} /> {t("Abrir descarga en Drive")}
      </button>
      <button type="button" className="primary-button" disabled={busy} onClick={onInstall}>
        <HardDriveDownload size={16} /> {installed ? t("Reinstalar automáticamente") : t("Instalar automáticamente")}
      </button>
    </div>
  );
}
