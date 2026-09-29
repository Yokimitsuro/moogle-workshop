import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { t } from "./i18n";
import { cancellationProgressLabel, installPhaseLabel, installProgressDetail, installProgressPercent,
  type InstallProgress } from "./ProfileInstallation";
import type { ProfileSummary } from "./types";
import "./installation.css";

type PlayResult = { status: "ready" } | { status: "luaConsent"; key: string; version: string;
  panaceaVersion: string | null; installPanacea: boolean; scripts: string[]; plugins: string[];
  replacementFiles: string[]; existingRuntime: boolean };

export function profilePreparationExitAction(progress: InstallProgress | null): "cancel" | "background" {
  return progress?.cancellable === false ? "background" : "cancel";
}

/** One Play request, including under React Strict Mode. Native code owns preparation and launch. */
export function ProfilePlay({ root, productId, gameId, gameName, profile, onClose }: {
  root: string; productId: string; gameId: string; gameName: string;
  profile: ProfileSummary | null; onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const execution = useRef<Promise<PlayResult> | null>(null);
  const operationId = useRef(crypto.randomUUID());
  const running = useRef(true);
  const backgroundedRef = useRef(false);
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [progress, setProgress] = useState<InstallProgress | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const [backgrounded, setBackgrounded] = useState(false);
  const [luaConsent, setLuaConsent] = useState<Extract<PlayResult, { status: "luaConsent" }> | null>(null);
  const [acceptedKey, setAcceptedKey] = useState<string | null>(null);
  const [acknowledged, setAcknowledged] = useState(false);
  const percent = installProgressPercent(progress);
  const progressDetail = installProgressDetail(progress);
  useEffect(() => {
    const origin = document.activeElement;
    const element = dialog.current;
    element?.showModal();
    let alive = true;
    let timer: ReturnType<typeof setTimeout>;
    execution.current ??= invoke<PlayResult>("run_profile_launch", {
      root, productId, gameId, profileId: profile?.id ?? null, operationId: operationId.current,
      luaConsentKey: acceptedKey,
    });
    void execution.current.then((result) => {
      if (!alive) return;
      if (result.status === "luaConsent") { setLuaConsent(result); setAcknowledged(false); }
      else onClose();
    }, (reason) => {
      if (!alive) return;
      const message = String(reason);
      if (backgroundedRef.current && isExpectedCancellation(message)) onClose();
      else setError(message);
    }).finally(() => {
      running.current = false;
      if (alive) { setBusy(false); setProgress(null); }
    });
    async function poll() {
      try {
        const value = await invoke<InstallProgress | null>("profile_install_progress");
        if (alive && value?.operationId === operationId.current) setProgress(value);
      } catch { /* The operation result, not the progress poll, determines success. */ }
      if (alive && running.current) timer = setTimeout(() => void poll(), 250);
    }
    void poll();
    return () => {
      alive = false; clearTimeout(timer); element?.close();
      if (origin instanceof HTMLElement && origin.isConnected) origin.focus({ preventScroll: true });
    };
    // Only explicit consent can start a second request. Hover/focus/rerenders cannot.
  }, [acceptedKey]);
  function approveLua() {
    if (running.current || !luaConsent || !acknowledged) return;
    running.current = true;
    execution.current = null;
    operationId.current = crypto.randomUUID();
    setBusy(true); setError(null); setProgress(null); setCancelling(false);
    setAcceptedKey(luaConsent.key); setLuaConsent(null);
  }
  async function cancel() {
    if (cancelling) return;
    // A rollback that already crossed its write boundary cannot be stopped
    // safely, but it must never trap the user inside a modal.
    // Keep this component mounted so progress and failures remain visible in the
    // non-modal status panel.
    backgroundedRef.current = true;
    dialog.current?.close();
    setBackgrounded(true);
    if (profilePreparationExitAction(progress) === "background") return;
    setCancelling(true);
    try {
      await invoke("cancel_profile_install", { operationId: operationId.current });
    }
    catch (reason) { setError(String(reason)); setCancelling(false); }
  }
  if (backgrounded) {
    return <BackgroundRestoration gameName={gameName} busy={busy} error={error}
      progress={progress} onClose={onClose} />;
  }
  return <dialog ref={dialog} className="profile-launch-dialog installation-dialog" data-controller-dialog
    aria-labelledby="prepare-play-title"
    onCancel={(event) => {
      event.preventDefault();
      if (!running.current) onClose();
      else void cancel();
    }}>
    <h2 id="prepare-play-title">{t("Preparando el juego")}</h2>
    <p>{gameName}</p>
    <p>{t("Perfil")}: <strong>{profile?.name ?? t("Sin perfil")}</strong></p>
    <p>{t("Los cambios de mods se aplican antes de jugar. Si el perfil no ha cambiado, no se reconstruye.")}</p>
    {luaConsent && !busy && <LuaConsentReview luaConsent={luaConsent} acknowledged={acknowledged} setAcknowledged={setAcknowledged} />}
    {busy && <div className="installation-progress" role="status">
      <div className="installation-progress-header">
        <strong>{cancelling
          ? cancellationProgressLabel(progress)
          : installPhaseLabel(progress?.phase ?? "checking")}</strong>
        {progressDetail && <span>{progressDetail}</span>}
      </div>
      <progress aria-label={t("Procesando archivos…")} max={100} value={percent} />
      <p>{t("No cierres la aplicación ni inicies el juego hasta terminar.")}</p>
    </div>}
    {error && <p className="installation-error" role="alert">{error}</p>}
    <div className="profile-launch-actions">
      {luaConsent && !busy && <button type="button" className="primary-button" disabled={!acknowledged}
        onClick={approveLua}>{luaConsent.replacementFiles.length > 0 ? t("Guardar copia y jugar") : t("Autorizar y jugar")}</button>}
      {busy && <button type="button" className="secondary-button" autoFocus
        disabled={cancelling} onClick={() => void cancel()}>
        {t(profilePreparationExitAction(progress) === "background" ? "Continuar en segundo plano" : "Cancelar")}
      </button>}
      <button type="button" className="secondary-button" data-close-installation disabled={busy}
        onClick={onClose}>{t("Cerrar")}</button>
    </div>
  </dialog>;
}

export function isExpectedCancellation(message: string): boolean {
  return /\bcancel(?:led|ed|lation)\b/i.test(message);
}

export function BackgroundRestoration({ gameName, busy, error, progress, onClose }: {
  gameName: string; busy: boolean; error: string | null; progress: InstallProgress | null;
  onClose: () => void;
}) {
  const percent = installProgressPercent(progress);
  const detail = installProgressDetail(progress);
  return <aside className="background-restoration" data-background-installation
    role={error ? "alert" : "status"}
    aria-live="polite" aria-labelledby="background-restoration-title">
    <div className="background-restoration-copy">
      <strong id="background-restoration-title">
        {busy ? t("La restauración segura continúa en segundo plano")
          : error ? t("La restauración necesita atención") : t("Restauración completada")}
      </strong>
      <span>{gameName}</span>
      {busy && <small>{t("Puedes seguir usando Moogle Workshop. Mantén la aplicación abierta y no inicies ningún juego hasta que termine.")}</small>}
      {!busy && error && <small>{t("No se pudo completar la restauración. Abre Recuperación en Ajustes antes de volver a jugar.")}</small>}
    </div>
    {busy && <div className="background-restoration-progress">
      <div><span>{cancellationProgressLabel(progress)}</span>{detail && <span>{detail}</span>}</div>
      <progress aria-label={t("Procesando archivos…")} max={100} value={percent} />
    </div>}
    {!busy && error && <p className="installation-error">{error}</p>}
    {!busy && <button type="button" className="secondary-button" data-close-installation
      onClick={onClose}>{t("Cerrar")}</button>}
  </aside>;
}

export function LuaConsentReview({ luaConsent, acknowledged, setAcknowledged }: {
  luaConsent: Extract<PlayResult, { status: "luaConsent" }>;
  acknowledged: boolean; setAcknowledged: (value: boolean) => void;
}) {
  return <section className="lua-runtime-consent">
      <h3>{t("Este perfil ejecuta código externo")}</h3>
      <p>{luaConsent.installPanacea
        ? (luaConsent.scripts.length > 0
          ? t("Se descargarán Panacea {panaceaVersion} y LuaBackend Hook {version} de sus repositorios oficiales. Ambos paquetes se verificarán antes de modificar el juego.", { panaceaVersion: luaConsent.panaceaVersion ?? "", version: luaConsent.version })
          : t("Se descargará Panacea {version} de su repositorio oficial y se verificará antes de modificar el juego.", { version: luaConsent.panaceaVersion ?? "" }))
        : luaConsent.existingRuntime
          ? t("Se reutilizará el runtime compatible ya instalado. No se sustituirá ni descargará ninguna DLL del cargador.")
          : t("Se descargará LuaBackend Hook {version} de su repositorio oficial y se verificará su hash.", { version: luaConsent.version })}</p>
      <p>{t("Los scripts Lua y plugins DLL se ejecutan dentro del juego, sin aislamiento. Los archivos auxiliares son utilizados por esos plugins. Pueden modificar memoria, acceder a archivos y conectarse a servicios externos. Usa solo mods de confianza y conserva una copia de tus partidas.")}</p>
      {luaConsent.scripts.length > 0 && <details><summary>{t("Scripts que se ejecutarán ({count})", { count: luaConsent.scripts.length })}</summary>
        <ul className="lua-script-list">{luaConsent.scripts.map((script) => <li key={script}>{script}</li>)}</ul>
      </details>}
      {luaConsent.plugins.length > 0 && <details><summary>{t("Archivos nativos del perfil ({count})", { count: luaConsent.plugins.length })}</summary>
        <ul className="lua-script-list">{luaConsent.plugins.map((plugin) => <li key={plugin}>{plugin}</li>)}</ul>
      </details>}
      <p>{t("Solo se cargará el código externo de este perfil. Al desactivar los mods y jugar se restaurará exactamente la configuración anterior.")}</p>
      {luaConsent.installPanacea && <p>{t("El cargador, sus dependencias, la configuración y los archivos del perfil se instalarán en una sola transacción recuperable. Al jugar sin este perfil se restaurará el estado anterior.")}</p>}
      {luaConsent.replacementFiles.length > 0 && <div role="note">
        <h4>{t(luaConsent.existingRuntime ? "Configuración existente detectada" : "Cargador existente detectado")}</h4>
        <p>{luaConsent.existingRuntime
          ? t("Se guardará una copia de la configuración indicada antes de activar este perfil. Las DLL del runtime permanecerán intactas y la configuración anterior se restaurará al volver a jugar sin perfil.")
          : t("Se guardará una copia de estos archivos antes de sustituirlos. El cargador se comparte con los juegos de esta colección; su configuración anterior quedará desactivada hasta restaurarla.")}</p>
        <ul>{luaConsent.replacementFiles.map((file) => <li key={file}><code>{file}</code></li>)}</ul>
      </div>}
      <label className="lua-consent-checkbox"><input type="checkbox" checked={acknowledged}
        onChange={(event) => setAcknowledged(event.target.checked)} />
        <span>{luaConsent.replacementFiles.length > 0
          ? t("Confío en este código externo y autorizo sustituir temporalmente los archivos indicados conservando una copia recuperable.")
          : t("Confío en este código externo y autorizo instalar el runtime para este perfil.")}</span>
      </label>
  </section>;
}
