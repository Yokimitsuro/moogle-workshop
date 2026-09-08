import { DownloadCloud, FolderOpen, Gamepad2, RefreshCw, Trash2, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import {
  cancelKhMelonMixOperation,
  chooseKhMelonMixRomDirectory,
  getKhMelonMixProgress,
  getKhMelonMixStatus,
  installKhMelonMix,
  launchKhMelonMix,
  removeKhMelonMix,
  setKhMelonMixRomDirectory,
} from "./api";
import { t } from "./i18n";
import type { KhMelonMixProgress, KhMelonMixStatus } from "./types";

function progressLabel(phase: string): string {
  const labels: Record<string, string> = {
    checking: "Comprobando instalación…",
    downloading: "Descargando…",
    validating: "Comprobando paquete…",
    planned: "Preparando archivos…",
    staging: "Preparando archivos…",
    staged: "Comprobando archivos…",
    validated: "Comprobando archivos…",
    backedup: "Preparando archivos…",
    backup: "Preparando archivos…",
    committing: "Finalizando…",
    installing: "Finalizando…",
    committed: "Finalizando…",
    restoring: "Restaurar originales",
  };
  return t(labels[phase] ?? phase);
}

export function KhMelonMixPanel({ root }: { root: string | null }) {
  const [status, setStatus] = useState<KhMelonMixStatus | null>(null);
  const [progress, setProgress] = useState<KhMelonMixProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmReplacement, setConfirmReplacement] = useState(false);

  const refresh = useCallback(async () => {
    if (!root) {
      setStatus(null);
      return;
    }
    try {
      setStatus(await getKhMelonMixStatus(root));
      setError(null);
    } catch (reason) {
      setError(String(reason));
    }
  }, [root]);

  useEffect(() => { void refresh(); }, [refresh]);
  useEffect(() => {
    if (!busy) return;
    const timer = window.setInterval(() => {
      void getKhMelonMixProgress().then(setProgress).catch(() => undefined);
    }, 250);
    return () => window.clearInterval(timer);
  }, [busy]);

  async function run(operation: (id: string) => Promise<KhMelonMixStatus>) {
    const id = crypto.randomUUID();
    setBusy(true);
    setProgress({ operationId: id, phase: "checking", completed: 0, total: 0, cancellable: true });
    setError(null);
    try {
      setStatus(await operation(id));
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
      setProgress(null);
    }
  }

  async function chooseRoms() {
    if (!root) return;
    const directory = await chooseKhMelonMixRomDirectory();
    if (!directory) return;
    try {
      setStatus(await setKhMelonMixRomDirectory(root, directory));
      setError(null);
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function play(game: "days" | "recoded") {
    if (!root) return;
    try {
      await launchKhMelonMix(root, game);
      setError(null);
    } catch (reason) {
      setError(String(reason));
    }
  }

  const percent = progress?.total
    ? Math.min(100, Math.round((progress.completed / progress.total) * 100))
    : null;

  return (
    <section className="tool-panel" aria-labelledby="khmelonmix-title" aria-busy={busy}>
      <div className="tool-panel-heading">
        <div>
          <small>{t("Juegos de Nintendo DS")}</small>
          <h2 id="khmelonmix-title">KHMelonMix</h2>
          <p>{t("Juega a 358/2 Days y Re:coded desde tu colección de PC. Las ROM permanecen en la carpeta que elijas.")}</p>
        </div>
        <span className="tool-version">v{status?.version ?? "0.9.3"}</span>
      </div>

      {!root && <p className="tool-notice">{t("Configura primero una instalación válida de KH 1.5+2.5.")}</p>}
      {root && status && !status.supported && (
        <p className="tool-error">{t("La instalación automática solo está disponible en Windows de 64 bits.")}</p>
      )}
      {error && <p className="tool-error" role="alert">{t(error)}</p>}
      {status?.issue && <p className="tool-notice">{t(status.issue)}</p>}

      {status?.needsReplacementConfirmation && (
        <label className="tool-confirm">
          <input type="checkbox" checked={confirmReplacement}
            onChange={(event) => setConfirmReplacement(event.currentTarget.checked)} />
          <span>{t("Ya existe otro ejecutable en el destino. Sustituirlo con copia recuperable.")}</span>
        </label>
      )}

      {progress && (
        <div className="tool-progress" role="status">
          <div><strong>{progressLabel(progress.phase)}</strong><span>{percent === null ? "…" : `${percent}%`}</span></div>
          <progress max={progress.total || undefined} value={progress.total ? progress.completed : undefined} />
          {progress.cancellable && (
            <button type="button" className="secondary-button" onClick={() => void cancelKhMelonMixOperation(progress.operationId)}>
              <X size={16} /> {t("Cancelar")}
            </button>
          )}
        </div>
      )}

      <div className="tool-actions">
        {!status?.installed ? (
          <button type="button" className="primary-button" disabled={!root || busy || !status?.supported || (!!status?.needsReplacementConfirmation && !confirmReplacement)}
            onClick={() => root && void run((id) => installKhMelonMix(root, confirmReplacement, id))}>
            {busy ? <RefreshCw className="spinning" size={16} /> : <DownloadCloud size={16} />}
            {t("Instalar KHMelonMix")}
          </button>
        ) : (
          <span className="tool-installed">{t("Instalado y verificado")}</span>
        )}
        <button type="button" className="secondary-button" disabled={!root || busy} onClick={() => void chooseRoms()}>
          <FolderOpen size={16} /> {t("Elegir carpeta de ROMs")}
        </button>
        {status?.managed && (
          <button type="button" className="danger-button" disabled={busy}
            onClick={() => root && void run((id) => removeKhMelonMix(root, id))}>
            <Trash2 size={16} /> {t("Desinstalar integración")}
          </button>
        )}
      </div>

      {status?.romDirectory && <code className="tool-path">{status.romDirectory}</code>}
      <div className="tool-games">
        <button type="button" disabled={!status?.installed || !status.daysAvailable || busy} onClick={() => void play("days")}>
          <Gamepad2 size={18} /><span><strong>358/2 Days</strong><small>{status?.daysAvailable ? t("ROM detectada") : "days.nds"}</small></span>
        </button>
        <button type="button" disabled={!status?.installed || !status.recodedAvailable || busy} onClick={() => void play("recoded")}>
          <Gamepad2 size={18} /><span><strong>Re:coded</strong><small>{status?.recodedAvailable ? t("ROM detectada") : "recoded.nds"}</small></span>
        </button>
      </div>
    </section>
  );
}
