import { useState, type RefObject } from "react";
import { launchKhMelonMix } from "../../api/khMelonMix";
import { activateModProfile, loadProfileState } from "../../api/profiles";
import { t } from "../../i18n";
import { errorText } from "../../shared/nativeErrors";
import type { ProductSlot, ProfileProduct, ProfileSummary } from "../../types";
import { profileInstallation } from "../installations/products";
import { khMelonMixLaunchId, khMelonMixProduct } from "../khmelonmix/khMelonMixGames";
import { profilesForGame } from "../profiles/gameProfiles";
import type { ModProfiles } from "../profiles/useModProfiles";

interface PendingLaunch {
  product: ProductSlot;
  gameId: string;
  root: string;
  profile: ProfileSummary | null;
}

/** Starts one game at a time, with the profile the player chose. */
export function useGameLaunch(
  profiles: ModProfiles,
  launchLock: RefObject<boolean>,
  setError: (error: string | null) => void,
) {
  const [launchingGame, setLaunchingGame] = useState<string | null>(null);
  const [pending, setPending] = useState<PendingLaunch | null>(null);

  async function start(gameId: string, action: () => Promise<void>) {
    launchLock.current = true;
    setLaunchingGame(gameId);
    setError(null);
    try {
      await action();
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      launchLock.current = false;
      setLaunchingGame(null);
    }
  }

  /** Reads the profile again before using it: it may have changed since it was shown. */
  async function activate(product: ProfileProduct, gameId: string, profileId: string | null) {
    if (!profileId) return null;
    const latest = await loadProfileState();
    const selected = profilesForGame(latest.profiles, product, gameId).find((item) => item.id === profileId);
    if (!selected) throw new Error(t("El perfil ya no está disponible para este juego. Elige otro."));
    profiles.setState(await activateModProfile(profileId));
    profiles.remember(gameId, profileId);
    return selected;
  }

  const blocked = () => launchLock.current || profiles.busy || pending !== null;

  function play(product: ProductSlot, gameId: string, profile: ProfileSummary | null) {
    if (blocked()) return;
    const installation = profileInstallation(product, profile);
    if (!installation) {
      setError(profile?.installation
        ? t("La instalación elegida para este perfil ya no está. Elige otra en Perfiles.")
        : t("Configura y valida primero la instalación de esta colección"));
      return;
    }
    void start(gameId, async () => {
      const selected = await activate(product, gameId, profile?.id ?? null);
      setPending({ product, gameId, root: installation.root, profile: selected });
    });
  }

  function playDs(gameId: string, profileId: string | null) {
    if (blocked()) return;
    const launchId = khMelonMixLaunchId(gameId);
    if (!launchId) {
      setError(t("Este juego no se puede iniciar con KHMelonMix"));
      return;
    }
    void start(gameId, async () => {
      await activate(khMelonMixProduct, gameId, profileId);
      await launchKhMelonMix(launchId, profileId);
    });
  }

  function close() {
    setPending(null);
  }

  /** False when no launch was waiting. */
  function dismiss(): boolean {
    close();
    return pending !== null;
  }

  return {
    launchingGame,
    pending,
    /** Profiles must not change while they are being saved or a game is starting. */
    locked: profiles.busy || launchingGame !== null || pending !== null,
    play,
    playDs,
    close,
    dismiss,
  };
}

export type GameLaunch = ReturnType<typeof useGameLaunch>;
