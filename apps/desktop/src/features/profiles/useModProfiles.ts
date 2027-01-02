import { useEffect, useRef, useState, type RefObject } from "react";
import { loadModLibrary, removeModPackage } from "../../api/mods";
import { assignModToProfile, createModProfile, loadProfileState } from "../../api/profiles";
import { t } from "../../i18n";
import { gameLabels } from "../../shared/gameLabels";
import { errorText } from "../../shared/nativeErrors";
import type { LibraryState, ModSummary, ProfileProduct, ProfileState, ProfileSummary } from "../../types";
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

interface ModAction {
  kind: "assign" | "remove";
  mod: ModSummary;
  /** The ones that are on in the profiles that get the mod. */
  options?: string[];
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
  /** Only the first one is shown. The others wait, because several mods can be added at once. */
  const [modActions, setModActions] = useState<ModAction[]>([]);
  const modAction = modActions.at(0) ?? null;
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

  function showLibrary(library: LibraryState) {
    setMods(library.mods);
    setState(library.profiles);
  }

  function nextModAction() {
    setDialogError(null);
    setModActions((current) => current.slice(1));
  }

  /** One change at a time, and none while a game is starting. Returns whether it was done. */
  async function save(
    action: () => Promise<void>, onFailure: (message: string) => void | Promise<void>,
  ): Promise<boolean> {
    if (launchLock.current || saving.current) return false;
    saving.current = true;
    setBusy(true);
    setDialogError(null);
    setError(null);
    try {
      await action();
      return true;
    } catch (reason) {
      await onFailure(errorText(reason));
      return false;
    } finally {
      saving.current = false;
      setBusy(false);
    }
  }

  function change(action: () => Promise<ProfileState>) {
    return save(async () => setState(await action()), (message) => {
      setError(message);
      // A dialog covers the page, so it says it too.
      setDialogError(message);
    });
  }

  function openModAction(kind: "assign" | "remove", mod: ModSummary) {
    return save(async () => {
      setState(await loadProfileState());
      setModActions((current) => [...current, { kind, mod }]);
    }, setError);
  }

  function removeMod(mod: ModSummary) {
    return save(async () => {
      showLibrary(await removeModPackage(mod.id, mod.version,
        profilesUsingRelease(state.profiles, mod).map((profile) => profile.id)));
      nextModAction();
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

  function addMod(mod: ModSummary, profile: ProfileSummary, options: string[] = []) {
    const variant = compatibleVariant(mod, profile);
    if (!variant) {
      setError(t("Este mod no contiene una variante compatible con el perfil"));
      return;
    }
    void change(() => assignModToProfile(profile.id, mod.id, mod.version, variant.id, options));
  }

  /** Shows an imported mod at once and returns the profiles that already have it. */
  async function registerImport(mod: ModSummary, options: string[] = []): Promise<ProfileSummary[]> {
    const [mods, loaded] = await Promise.all([loadModLibrary(), loadProfileState()]);
    showLibrary({ mods, profiles: loaded });
    const prepared = loaded.profiles.filter((profile) => mod.autoProfileIds?.includes(profile.id));
    for (const { gameId, id } of prepared) if (gameId) remember(gameId, id);
    if (mod.needsProfile || !prepared.length) {
      setDialogError(null);
      setModActions((current) => [...current, { kind: "assign", mod, options }]);
    }
    return prepared;
  }

  function openPicker(profileId: string) {
    setDialogError(null);
    setPickerProfileId(profileId);
  }

  function closeModAction() {
    if (!saving.current) nextModAction();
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
    showLibrary,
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
