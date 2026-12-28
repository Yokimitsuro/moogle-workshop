import {
  DownloadCloud,
  ExternalLink,
  FolderOpen,
  HardDriveDownload,
  PackageCheck,
  Play,
  RefreshCw,
  Settings2,
  Trash2,
  TriangleAlert,
  X,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import {
  cancelKhMelonMixOperation,
  chooseKhMelonMixInstallDirectory,
  chooseKhMelonMixRomDirectory,
  getKhMelonMixProgress,
  getKhMelonMixStatus,
  getKhMelonMixUpdateStatus,
  installKhMelonMix,
  installKhMelonMixAssets,
  openKhMelonMixAssetsDownload,
  removeKhMelonMix,
  setKhMelonMixRomDirectory,
} from "./api";
import { t } from "./i18n";
import { transferSize } from "./transferSize";
import { explainError } from "./nativeErrors";
import { KH_DAYS_GAME_ID, KH_RECODED_GAME_ID, needsRoms } from "./khMelonMixGames";
import { GameProfilePicker } from "./ProfileLaunch";
import { gameStyle } from "./themes";
import type {
  KhMelonMixProgress,
  KhMelonMixStatus,
  KhMelonMixUpdateStatus,
  ProfileSummary,
} from "./types";

type InstallMode = "standalone" | "collection";
const KH_MELON_MIX_RELEASES = "https://github.com/vitor251093/KHMelonMix/releases";

function progressLabel(phase: string): string {
  const labels: Record<string, string> = {
    checking: "Comprobando instalación…",
    downloading: "Descargando…",
    validating: "Comprobando paquete…",
    planned: "Preparando archivos…",
    staging: "Preparando archivos…",
    staged: "Comprobando archivos…",
    validated: "Comprobando archivos…",
    backedup: "Creando copia de recuperación…",
    backup: "Creando copia de recuperación…",
    committing: "Finalizando…",
    installing: "Finalizando…",
    committed: "Finalizando…",
    restoring: "Restaurando archivos originales…",
  };
  return t(labels[phase] ?? phase);
}

function useStatus(root: string | null) {
  const [status, setStatus] = useState<KhMelonMixStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const refresh = useCallback(async () => {
    try {
      setStatus(await getKhMelonMixStatus(root));
      setError(null);
    } catch (reason) {
      setError(String(reason));
    }
  }, [root]);
  useEffect(() => { void refresh(); }, [refresh]);
  return { status, setStatus, error, setError, refresh };
}

export function KhMelonMixPanel({ root, onStatusChange }: {
  root: string | null;
  onStatusChange?: (status: KhMelonMixStatus) => void;
}) {
  const { status, setStatus, error, setError, refresh } = useStatus(root);
  const [update, setUpdate] = useState<KhMelonMixUpdateStatus | null>(null);
  const [progress, setProgress] = useState<KhMelonMixProgress | null>(null);
  const [busy, setBusy] = useState(false);
  const [mode, setMode] = useState<InstallMode>("collection");
  const [standaloneRoot, setStandaloneRoot] = useState<string | null>(null);
  const [confirmReplacement, setConfirmReplacement] = useState(false);

  useEffect(() => {
    void getKhMelonMixUpdateStatus().then(setUpdate).catch(() => undefined);
  }, [status?.version]);
  useEffect(() => {
    if (status?.installationMode) setMode(status.installationMode);
  }, [status?.installationMode]);
  useEffect(() => {
    if (status) onStatusChange?.(status);
  }, [onStatusChange, status]);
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
      const next = await operation(id);
      setStatus(next);
      await refresh();
    } catch (reason) {
      // The files may have changed before it failed; refreshing clears the error.
      await refresh();
      setError(String(reason));
    } finally {
      setBusy(false);
      setProgress(null);
    }
  }

  async function chooseStandaloneRoot() {
    const directory = await chooseKhMelonMixInstallDirectory();
    if (directory) setStandaloneRoot(directory);
  }

  async function chooseRoms() {
    const directory = await chooseKhMelonMixRomDirectory();
    if (!directory) return;
    try {
      setStatus(await setKhMelonMixRomDirectory(directory));
      setError(null);
    } catch (reason) {
      setError(String(reason));
    }
  }

  const installRoot = mode === "collection" ? root : standaloneRoot;
  const requiresConfirmation = mode === "collection" && !status?.configured;
  const percent = progress?.total
    ? Math.min(100, Math.round((progress.completed / progress.total) * 100))
    : null;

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
        <p className="tool-error">{t("La instalación automática solo está disponible en Windows de 64 bits.")}</p>
      )}

      {!status?.installed && (
        <div className="tool-setup">
          <h3>{t("¿Cómo quieres instalarlo?")}</h3>
          <div className="tool-mode-grid" role="radiogroup" aria-label={t("Modo de instalación") }>
            <button type="button" role="radio" aria-checked={mode === "collection"}
              className={mode === "collection" ? "selected" : ""} onClick={() => setMode("collection")}
              disabled={!root}>
              <PackageCheck size={21} />
              <span><strong>{t("Integrado en la colección")}</strong><small>{t("Sustituye el launcher con una copia recuperable y permite iniciar desde la colección de Steam.")}</small></span>
            </button>
            <button type="button" role="radio" aria-checked={mode === "standalone"}
              className={mode === "standalone" ? "selected" : ""} onClick={() => setMode("standalone")}>
              <HardDriveDownload size={21} />
              <span><strong>{t("Sin colección")}</strong><small>{t("Instala todos los archivos oficiales en una carpeta vacía independiente.")}</small></span>
            </button>
          </div>
          {mode === "collection" && !root && (
            <p className="tool-warning"><TriangleAlert size={18} />{t("Primero configura una instalación válida de KH 1.5+2.5, o elige Sin colección.")}</p>
          )}
          {mode === "standalone" && (
            <button type="button" className="secondary-button" onClick={() => void chooseStandaloneRoot()} disabled={busy}>
              <FolderOpen size={16} />
              {standaloneRoot ? t("Cambiar carpeta vacía") : t("Elegir carpeta vacía")}
            </button>
          )}
          {standaloneRoot && mode === "standalone" && <code className="tool-path">{standaloneRoot}</code>}
          {requiresConfirmation && (
            <label className="tool-confirm">
              <input type="checkbox" checked={confirmReplacement}
                onChange={(event) => setConfirmReplacement(event.currentTarget.checked)} />
              <span>{t("Crear una copia recuperable del launcher actual y activar la integración de la colección.")}</span>
            </label>
          )}
        </div>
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

      {progress && (
        <div className="tool-progress" role="status">
          <div><strong>{progressLabel(progress.phase)}</strong><span>{progress.phase === "downloading" ? transferSize(progress.completed, progress.total)
            : percent === null ? "…" : `${percent}%`}</span></div>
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
          <button type="button" className="primary-button"
            disabled={!installRoot || busy || !status?.supported || (requiresConfirmation && !confirmReplacement)}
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
        <div className="tool-assets">
          <div><strong>{t("Mejoras opcionales de audio y vídeo")}</strong>
            <small>{status.assetsInstalled ? t("Assets instalados") : t("Descarga la carpeta oficial; Moogle Workshop encontrará el ZIP o la carpeta en Descargas.")}</small></div>
          <button type="button" className="secondary-button" onClick={() => void openKhMelonMixAssetsDownload()}>
            <ExternalLink size={16} /> {t("Abrir descarga en Drive")}
          </button>
          <button type="button" className="primary-button" disabled={busy}
            onClick={() => void run((id) => installKhMelonMixAssets(id))}>
            <HardDriveDownload size={16} /> {status.assetsInstalled ? t("Reinstalar automáticamente") : t("Instalar automáticamente")}
          </button>
        </div>
      )}
    </section>
  );
}

export function KhMelonMixLibraryGames({ status, profiles, selectedGame, selectedProfile,
  launchingGame, onSelectProfile, onPlay, onConfigure }: {
  status: KhMelonMixStatus | null;
  profiles: ProfileSummary[];
  selectedGame: string | null;
  selectedProfile: (gameId: string) => ProfileSummary | null;
  launchingGame: string | null;
  onSelectProfile: (gameId: string, profileId: string | null) => void;
  onPlay: (gameId: string, profileId: string | null) => void;
  onConfigure: () => void;
}) {
  if (!status?.installed) return null;
  const games = [
    { id: KH_DAYS_GAME_ID, short: "Days", name: "KINGDOM HEARTS 358/2 Days", available: status.daysAvailable, file: "days.nds" },
    { id: KH_RECODED_GAME_ID, short: "Re:coded", name: "KINGDOM HEARTS Re:coded", available: status.recodedAvailable, file: "recoded.nds" },
  ].filter((game) => game.available && (!selectedGame || selectedGame === game.id));
  if (!games.length) return null;
  return (
    <section className="ds-library" aria-labelledby="ds-library-title">
      <div className="section-heading">
        <div><small>{t("Nintendo DS mediante KHMelonMix")}</small><h2 id="ds-library-title">{t("Tus ROMs")}</h2></div>
        <button type="button" className="secondary-button" onClick={onConfigure}><Settings2 size={16} />{t("Configurar")}</button>
      </div>
      {!status.romDirectory && (
        <p className="tool-warning" role="alert"><TriangleAlert size={18} />
          <span><strong>{t("Aún no has seleccionado una carpeta de ROMs.")}</strong><small>{t("Configúrala para mostrar y jugar tus títulos de Nintendo DS.")}</small></span>
        </p>
      )}
      <div className="library-games">
        {games.map((game) => (
          <article className="library-game" style={gameStyle(game.id)} key={game.id}
            data-search-target={`game:${game.id}:khmelonmix`}>
            <div className="library-game-mark"><span>{game.short}</span></div>
            <div className="library-game-copy">
              <strong>{game.name}</strong>
              <small>{game.available ? t("ROM detectada") : t("No encontrada: {file}", { file: game.file })}</small>
            </div>
            <GameProfilePicker gameName={game.name}
              profiles={profiles.filter((profile) => profile.gameId === game.id && profile.productId === "khmelonmix")}
              selected={selectedProfile(game.id)} disabled={launchingGame !== null}
              onSelect={(id) => onSelectProfile(game.id, id)} />
            <div className="library-game-actions ds-game-actions">
              <button type="button" className="secondary-button" disabled
                title={t("La compatibilidad con mods para estos juegos llegará más adelante.")}>
                <Settings2 size={16} />{t("Mods próximamente")}
              </button>
              <button type="button" className="play-button" disabled={launchingGame !== null}
                onClick={() => onPlay(game.id, selectedProfile(game.id)?.id ?? null)}>
                {launchingGame === game.id ? <RefreshCw className="spinning" size={16} /> : <Play size={16} fill="currentColor" />}
                {t("Jugar")}
              </button>
            </div>
          </article>
        ))}
      </div>
    </section>
  );
}
