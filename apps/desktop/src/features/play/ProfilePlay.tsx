import { useEffect, useRef, useState } from "react";
import { cancelLaunch, getInstallProgress, launchGame,
  type InstallProgress, type PlayResult } from "../../api/play";
import { noteSteamCloudOff, openSteamProperties } from "../../api/saves";
import { t } from "../../i18n";
import { explainError } from "../../shared/nativeErrors";
import { useDialog } from "../../shared/useDialog";
import type { ProfileSummary } from "../../types";
import { BackgroundRestoration } from "./BackgroundRestoration";
import { CodeReviewPanel } from "./CodeReviewPanel";
import { InstallProgressPanel } from "./InstallProgressPanel";
import { SteamCloudPanel } from "./SteamCloudPanel";
import "./installation.css";

export function profilePreparationExitAction(progress: InstallProgress | null): "cancel" | "background" {
  return progress?.cancellable === false ? "background" : "cancel";
}

/** One Play request, including under React Strict Mode. Native code owns preparation and launch. */
export function ProfilePlay({ root, productId, gameId, gameName, profile, onClose }: {
  root: string; productId: string; gameId: string; gameName: string;
  profile: ProfileSummary | null; onClose: () => void;
}) {
  const dialog = useDialog();
  const execution = useRef<Promise<PlayResult> | null>(null);
  const operationId = useRef(crypto.randomUUID());
  const running = useRef(true);
  const backgroundedRef = useRef(false);
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [progress, setProgress] = useState<InstallProgress | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const [backgrounded, setBackgrounded] = useState(false);
  /** What the player has to do before the game can start. */
  const [pending, setPending] = useState<Exclude<PlayResult, { status: "ready" }> | null>(null);
  const luaConsent = pending?.status === "luaConsent" ? pending : null;
  const [request, setRequest] = useState<{ acceptedKey: string | null }>({ acceptedKey: null });
  const { acceptedKey } = request;
  const [acknowledged, setAcknowledged] = useState(false);
  useEffect(() => {
    let alive = true;
    let timer: ReturnType<typeof setTimeout>;
    execution.current ??= launchGame({
      root, productId, gameId, profileId: profile?.id ?? null, operationId: operationId.current,
      luaConsentKey: acceptedKey,
    });
    void execution.current.then((result) => {
      if (!alive) return;
      if (result.status === "ready") onClose();
      else { setPending(result); setAcknowledged(false); }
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
        const value = await getInstallProgress();
        if (alive && value?.operationId === operationId.current) setProgress(value);
      } catch { /* The operation result, not the progress poll, determines success. */ }
      if (alive && running.current) timer = setTimeout(() => void poll(), 250);
    }
    void poll();
    return () => { alive = false; clearTimeout(timer); };
    // Only an answer of the player can start a second request. Hover/focus/rerenders cannot.
  }, [request]);
  function tryAgain(key: string | null) {
    running.current = true;
    execution.current = null;
    operationId.current = crypto.randomUUID();
    setBusy(true); setError(null); setProgress(null); setCancelling(false);
    setPending(null); setRequest({ acceptedKey: key });
  }
  function approveLua() {
    if (running.current || !luaConsent || !acknowledged) return;
    tryAgain(luaConsent.key);
  }
  async function confirmCloudOff() {
    if (running.current) return;
    running.current = true;
    try { await noteSteamCloudOff(gameId); tryAgain(acceptedKey); }
    catch (reason) { running.current = false; setError(String(reason)); }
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
      await cancelLaunch(operationId.current);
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
    {pending?.status === "steamCloud" && !busy && <SteamCloudPanel onOpen={() => {
      openSteamProperties(gameId).catch((reason: unknown) => setError(String(reason)));
    }} />}
    {luaConsent && !busy && <CodeReviewPanel review={luaConsent} acknowledged={acknowledged} setAcknowledged={setAcknowledged} />}
    {busy && <InstallProgressPanel progress={progress} cancelling={cancelling} />}
    {error && <p className="installation-error" role="alert">{explainError(error)}</p>}
    <div className="profile-launch-actions">
      {luaConsent && !busy && <button type="button" className="primary-button" disabled={!acknowledged}
        onClick={approveLua}>{t("Autorizar y jugar")}</button>}
      {pending?.status === "steamCloud" && !busy && <button type="button" className="primary-button"
        onClick={() => void confirmCloudOff()}>{t("Ya está desactivada")}</button>}
      {busy && <button type="button" className="secondary-button" autoFocus data-close-question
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
