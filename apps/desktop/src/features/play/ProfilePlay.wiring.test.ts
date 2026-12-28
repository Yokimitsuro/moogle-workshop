import { describe, expect, it } from "vitest";
import backSource from "../../app/backAction.ts?raw";
import playSource from "./ProfilePlay.tsx?raw";
import launchSource from "./useGameLaunch.ts?raw";

describe("Play preparation wiring", () => {
  it("uses one native preparation-and-launch job for profiles and vanilla play", () => {
    expect(playSource).toContain('invoke<PlayResult>("run_profile_launch"');
    expect(playSource).toContain("execution.current ??=");
    expect(playSource).toContain("profileId: profile?.id ?? null");
    expect(launchSource).toContain("setPending({ product, gameId, root: installation.root, profile: selected });");
  });
  it("requires explicit confirmation bound to the reviewed profile content", () => {
    expect(playSource).toContain("luaConsentKey: acceptedKey");
    expect(playSource).toContain("if (running.current || !luaConsent || !acknowledged) return;");
    expect(playSource).toContain("onClick={approveLua}");
    expect(playSource).not.toContain("onFocus={approveLua}");
  });
  it("dismisses the modal immediately while native cancellation continues", () => {
    expect(playSource).toContain('invoke("cancel_profile_install"');
    expect(playSource).toContain('await invoke("cancel_profile_install"');
    expect(playSource).toContain("dialog.current?.close()");
    expect(playSource).toContain("setBackgrounded(true)");
    expect(playSource.indexOf("dialog.current?.close()")).toBeLessThan(
      playSource.indexOf('await invoke("cancel_profile_install"'),
    );
    expect(playSource).toContain("data-close-installation disabled={busy}");
    expect(playSource).toContain("if (!running.current) onClose()");
    expect(playSource).toContain("value?.operationId === operationId.current");
    expect(playSource).toContain('profilePreparationExitAction(progress) === "background"');
    expect(playSource).not.toContain("disabled={cancelling || !progress?.cancellable}");
    expect(playSource).not.toContain("onMouseEnter");
  });

  it("keeps mandatory cleanup visible and blocks another launch", () => {
    expect(playSource).toContain("Keep this component mounted");
    expect(playSource).toContain("data-background-installation");
    expect(backSource).toContain('document.querySelector("[data-background-installation]")');
    expect(launchSource).toContain("launchLock.current || profiles.busy || pending !== null");
  });
});
