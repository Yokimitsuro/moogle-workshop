import { useEffect, useRef, useState, type RefObject } from "react";
import { loadModLibrary, removeModPackage } from "../../api/mods";
import { assignModToProfile, createModProfile, loadProfileState } from "../../api/profiles";
import { t } from "../../i18n";
import { gameLabels } from "../../shared/gameLabels";
import { errorText } from "../../shared/nativeErrors";
import type { ModSummary, ProfileProduct, ProfileState, ProfileSummary } from "../../types";
import { compatibleVariant, profilesUsingRelease } from "../mods/gameScope";
import {
  chosenGameProfile,
  gameProfileStorageKey,
  profilesForGame,
  readGameProfileChoices,
  seedGameProfileChoices,
  type GameProfileChoices,
} from "./gameProfiles";

function savedChoices(): GameProfileChoices {
  try { return readGameProfileChoices(localStorage.getItem(gameProfileStorageKey)); }
  catch { return {}; }
}

/** The imported mods, the profiles that use them and the dialogs that change both. */
export function useModProfiles(
  launchLock: RefObject<boolean>,
  setError: (error: string | null) => void,
) {
  const [mods, setMods] = useState<ModSummary[]>([]);
  const [state, setState] = useState<ProfileState>({ activeProfile: null, profiles: [] });
  const [choices, setChoices] = useState(savedChoices);
  const [loaded, setLoaded] = useState(false);
  const [busy, setBusy] = useState(false);
  const saving = useRef(false);
  const [modAction, setModAction] = useState<{ kind: "assign" | "remove"; mod: ModSummary } | null>(null);
  const [pickerProfileId, setPickerProfileId] = useState<string | null>(null);
  const [dialogError, setDialogError] = useState<string | null>(null);

  function reloadMods() {
    void loadModLibrary()
      .then(setMods)
      .catch((reason: unknown) => setError(errorText(reason)));
  }

  useEffect(() => {
    reloadMods();
    void loadProfileState()
      .then((loaded) => {
        setState(loaded);
        setChoices((current) => seedGameProfileChoices(current, loaded.profiles, loaded.activeProfile));
        setLoaded(true);
      })
      .catch((reason: unknown) => setError(errorText(reason)));
  }, [setError]);

  useEffect(() => {
    try { localStorage.setItem(gameProfileStorageKey, JSON.stringify(choices)); }
    catch { /* The choice still works for this session if storage is unavailable. */ }
  }, [choices]);

  /** One change at a time, and none while a game is starting. */
  async function save(action: () => Promise<void>, onFailure: (message: string) => void | Promise<void>) {
    if (launchLock.current || saving.current) return;
    saving.current = true;
    setBusy(true);
    setDialogError(null);
    setError(null);
    try {
      await action();
    } catch (reason) {
      await onFailure(errorText(reason));
    } finally {
      saving.current = false;
      setBusy(false);
    }
  }

  function change(action: () => Promise<ProfileState>) {
    return save(async () => setState(await action()), (message) => {
      setError(message);
      if (modAction || pickerProfileId) setDialogError(message);
    });
  }

  function openModAction(kind: "assign" | "remove", mod: ModSummary) {
    return save(async () => {
      setState(await loadProfileState());
      setModAction({ kind, mod });
    }, setError);
  }

  function removeMod(mod: ModSummary) {
    return save(async () => {
      const result = await removeModPackage(mod.id, mod.version,
        profilesUsingRelease(state.profiles, mod).map((profile) => profile.id));
      setMods(result.mods);
      setState(result.profiles);
      setModAction(null);
    }, async (message) => {
      setDialogError(message);
      try { setState(await loadProfileState()); } catch { /* Keep the original error. */ }
    });
  }

  function remember(gameId: string, profileId: string | null) {
    setChoices((current) => ({ ...current, [gameId]: profileId }));
  }

  /** Whether the player already chose what to play this game with, even if it was no profile. */
  function hasChosen(gameId: string) {
    return Object.hasOwn(choices, gameId);
  }

  function forGame(product: ProfileProduct, gameId: string) {
    return chosenGameProfile(profilesForGame(state.profiles, product, gameId), choices, gameId);
  }

  function create(product: ProfileProduct, gameId: string) {
    return change(async () => {
      const created = await createModProfile(product.id, gameId, gameLabels[gameId] ?? gameId);
      if (created.activeProfile) remember(gameId, created.activeProfile);
      return created;
    });
  }

  function addMod(mod: ModSummary, profile: ProfileSummary) {
    const variant = compatibleVariant(mod, profile);
    if (!variant) {
      setError(t("Este mod no contiene una variante compatible con el perfil"));
      return;
    }
    void change(() => assignModToProfile(profile.id, mod.id, mod.version, variant.id));
  }

  /** Shows an imported mod at once and returns the profiles that already have it. */
  async function registerImport(mod: ModSummary, related: ModSummary[]): Promise<ProfileSummary[]> {
    const imported = [...related, mod];
    setMods((current) => [
      ...current.filter((item) => !imported.some(
        (candidate) => candidate.id === item.id && candidate.version === item.version,
      )),
      ...imported,
    ]);
    const loaded = await loadProfileState();
    setState(loaded);
    const prepared = loaded.profiles.filter((profile) => mod.autoProfileIds?.includes(profile.id));
    for (const { gameId, id } of prepared) if (gameId) remember(gameId, id);
    if (mod.needsProfile || !prepared.length) {
      setDialogError(null);
      setModAction({ kind: "assign", mod });
    }
    return prepared;
  }

  function openPicker(profileId: string) {
    setDialogError(null);
    setPickerProfileId(profileId);
  }

  function closeModAction() {
    if (!saving.current) setModAction(null);
  }

  function closePicker() {
    if (!saving.current) setPickerProfileId(null);
  }

  /** Closes the open dialog, unless it is saving. False when there is none. */
  function dismissDialog(): boolean {
    if (pickerProfileId) closePicker();
    else if (modAction) closeModAction();
    else return false;
    return true;
  }

  return {
    mods,
    all: state.profiles,
    /** The saved profiles are already in the list. */
    loaded,
    busy,
    modAction,
    picker: state.profiles.find((profile) => profile.id === pickerProfileId),
    dialogError,
    setState,
    reloadMods,
    change,
    create,
    addMod,
    removeMod,
    remember,
    hasChosen,
    forGame,
    registerImport,
    openModAction,
    closeModAction,
    openPicker,
    closePicker,
    dismissDialog,
  };
}

export type ModProfiles = ReturnType<typeof useModProfiles>;
