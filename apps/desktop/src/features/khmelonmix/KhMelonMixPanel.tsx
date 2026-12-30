import {
  DownloadCloud,
  ExternalLink,
  FolderOpen,
  RefreshCw,
  Trash2,
  TriangleAlert,
} from "lucide-react";
import { installKhMelonMix, installKhMelonMixAssets, removeKhMelonMix } from "../../api/khMelonMix";
import { t } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import { InstallChoice } from "./InstallChoice";
import { needsRoms } from "./khMelonMixGames";
import { OperationProgress } from "./OperationProgress";
import { OptionalAssets } from "./OptionalAssets";
import { useKhMelonMixTool } from "./useKhMelonMixTool";
import type { KhMelonMixStatus } from "../../types";

const KH_MELON_MIX_RELEASES = "https://github.com/vitor251093/KHMelonMix/releases";

export function KhMelonMixPanel({ root, onStatusChange }: {
  root: string | null;
  onStatusChange?: (status: KhMelonMixStatus) => void;
}) {
  const {
    status, error, update, progress, busy, mode, setMode, standaloneRoot, chooseStandaloneRoot,
    confirmReplacement, setConfirmReplacement, installRoot, needsConfirmation, run, chooseRoms,
  } = useKhMelonMixTool(root, onStatusChange);

  return (
    <section className="tool-panel" aria-labelledby="khmelonmix-title" aria-busy={busy}>
      <div className="tool-panel-heading">
        <div>
          <small>{t("Juegos de Nintendo DS")}</small>
          <h2 id="khmelonmix-title">KHMelonMix</h2>
          <p>{t("Juega a 358/2 Days y Re:coded usando tus propias ROMs. Moogle Workshop nunca las descarga ni las sube.")}</p>
          <a href={KH_MELON_MIX_RELEASES} target="_blank" rel="noopener noreferrer">
            <ExternalLink size={14} /> {t("Versiones oficiales")}
          </a>
        </div>
        <span className="tool-version">v{status?.version ?? "0.9.3"}</span>
      </div>

      {error && <p className="tool-error" role="alert">{explainError(error)}</p>}
      {status?.issue && <p className="tool-notice">{explainError(status.issue)}</p>}
      {status && !status.supported && (
        <p className="tool-error">{t("La instalación automática solo está disponible en Windows y Linux de 64 bits.")}</p>
      )}

      {!status?.installed && (
        <InstallChoice root={root} inCollection={status?.inCollection !== false} mode={mode} standaloneRoot={standaloneRoot} busy={busy}
          confirmed={confirmReplacement} needsConfirmation={needsConfirmation} onMode={setMode}
          onChooseFolder={() => void chooseStandaloneRoot()} onConfirm={setConfirmReplacement} />
      )}

      {update?.available && status?.installed && (
        <div className="tool-update" role="status">
          <DownloadCloud size={20} />
          <span><strong>{t("Actualización disponible: v{version}", { version: update.latestVersion })}</strong>
            <small>{t("Se descargará del release oficial y se verificará antes de modificar archivos.")}</small></span>
          <button type="button" className="primary-button" disabled={busy}
            onClick={() => void run((id) => installKhMelonMix(status.installationRoot, status.installationMode!, true, id))}>
            {t("Actualizar")}
          </button>
        </div>
      )}

      {progress && <OperationProgress progress={progress} />}

      <div className="tool-actions">
        {!status?.installed ? (
          <button type="button" className="primary-button"
            disabled={!installRoot || busy || !status?.supported || (needsConfirmation && !confirmReplacement)}
            onClick={() => installRoot && void run((id) => installKhMelonMix(installRoot, mode, confirmReplacement, id))}>
            {busy ? <RefreshCw className="spinning" size={16} /> : <DownloadCloud size={16} />}
            {t("Instalar KHMelonMix")}
          </button>
        ) : (
          <span className="tool-installed">{t("Instalado")}</span>
        )}
        {status?.installed && (
          <button type="button" className="secondary-button" disabled={busy} onClick={() => void chooseRoms()}>
            <FolderOpen size={16} /> {t("Elegir carpeta de ROMs")}
          </button>
        )}
        {status?.managed && (
          <button type="button" className="danger-button tool-uninstall" disabled={busy}
            onClick={() => void run((id) => removeKhMelonMix(id))} title={t("Desinstalar integración")}
            aria-label={t("Desinstalar integración")}>
            <Trash2 size={16} />
          </button>
        )}
      </div>

      {status?.installed && needsRoms(status) && (
        <p className="tool-warning" role="alert"><TriangleAlert size={18} />
          <span><strong>{t("Selecciona tus ROMs para que aparezcan en la Biblioteca.")}</strong>
            <small>{t("La carpeta debe contener days.nds, recoded.nds o ambos.")}</small></span>
        </p>
      )}
      {status?.installed && status.romDirectory && <code className="tool-path">{status.romDirectory}</code>}

      {status?.installed && (
        <OptionalAssets installed={status.assetsInstalled} busy={busy}
          onInstall={() => void run((id) => installKhMelonMixAssets(id))} />
      )}
    </section>
  );
}
