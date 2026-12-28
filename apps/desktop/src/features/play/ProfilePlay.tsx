import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { t } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import { cancellationProgressLabel, installPhaseLabel, installProgressDetail, installProgressPercent,
  type InstallProgress } from "./ProfileInstallation";
import type { ProfileSummary } from "../../types";
import "./installation.css";

type PlayResult = { status: "ready" } | { status: "luaConsent"; key: string; version: string;
  panaceaVersion: string | null; installPanacea: boolean; mods: ReviewedMod[]; loaderChanged: boolean;
  replacementFiles: string[]; existingRuntime: boolean };
type ReviewedMod = { name: string; changed: boolean; files: string[] };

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
    {error && <p className="installation-error" role="alert">{explainError(error)}</p>}
    <div className="profile-launch-actions">
      {luaConsent && !busy && <button type="button" className="primary-button" disabled={!acknowledged}
        onClick={approveLua}>{t("Autorizar y jugar")}</button>}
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
    {!busy && error && <p className="installation-error">{explainError(error)}</p>}
    {!busy && <button type="button" className="secondary-button" data-close-installation
      onClick={onClose}>{t("Cerrar")}</button>}
  </aside>;
}

export function LuaConsentReview({ luaConsent, acknowledged, setAcknowledged }: {
  luaConsent: Extract<PlayResult, { status: "luaConsent" }>;
  acknowledged: boolean; setAcknowledged: (value: boolean) => void;
}) {
  const { mods, installPanacea, existingRuntime, replacementFiles } = luaConsent;
  const replacesLoader = replacementFiles.some((file) => /\.dll$/i.test(file));
  // Plugins run on Panacea alone; only scripts bring LuaBackend with it.
  const usesLua = mods.some((mod) => mod.files.some((file) => /^scripts\//i.test(file)));
  return <section className="lua-runtime-consent">
    <h3>{mods.length > 0 ? t("Este perfil incluye mods que ejecutan código")
      : t("Este perfil necesita un cargador de mods")}</h3>
    {mods.length > 0 && <>
      <ul className="lua-mod-list">{mods.map((mod, index) => <li key={index}>
        <strong>{mod.name}</strong>{mod.changed && <span>{t("Nuevo o cambiado")}</span>}
      </li>)}</ul>
      <p>{t("Funcionan dentro del juego y pueden abrir tus archivos o conectarse a internet. Usa solo mods de confianza y guarda una copia de tus partidas.")}</p>
    </>}
    {luaConsent.loaderChanged && <p>{t("El cargador de mods ha cambiado desde tu última autorización.")}</p>}
    {installPanacea
      ? <p>{t("Se instalará el cargador de mods de OpenKH. La primera vez se descargan unos 80 MB. Al jugar sin mods se quita.")}</p>
      : !existingRuntime && <p>{t("Se descargará e instalará LuaBackend, el cargador que usan estos mods. Al jugar sin mods se quita.")}</p>}
    {replacesLoader && <p>{t("El cargador que ya tienes se guardará y volverá al jugar sin mods. Hasta entonces no funcionará en los juegos de esta colección.")}</p>}
    <p>{t("Solo se te volverá a preguntar si algo cambia. Puedes retirar el permiso en Ajustes.")}</p>
    <details className="lua-technical-details">
      <summary>{t("Detalles técnicos")}</summary>
      {mods.map((mod, index) => <div key={index}>
        <strong>{mod.name}</strong>
        <ul className="lua-script-list">{mod.files.map((file) => <li key={file}>{file}</li>)}</ul>
      </div>)}
      {!existingRuntime && <p>{[installPanacea && `Panacea ${luaConsent.panaceaVersion ?? ""}`,
        (!installPanacea || usesLua) && `LuaBackend Hook ${luaConsent.version}`].filter(Boolean).join(" · ")}</p>}
      {replacementFiles.length > 0 && <div>
        <strong>{t("Archivos que se guardan y se recuperan al jugar sin mods")}</strong>
        <ul className="lua-script-list">{replacementFiles.map((file) => <li key={file}>{file}</li>)}</ul>
      </div>}
    </details>
    <label className="lua-consent-checkbox"><input type="checkbox" checked={acknowledged}
      onChange={(event) => setAcknowledged(event.target.checked)} />
      <span>{mods.length > 0 ? t("Confío en estos mods y quiero usarlos.")
        : t("Quiero instalar el cargador de mods.")}</span>
    </label>
  </section>;
}
