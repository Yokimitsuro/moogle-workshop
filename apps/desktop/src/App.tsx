import { availableLocales, localeNames, t, useLocale } from "./i18n";
import {
  ArrowDown,
  ArrowUp,
  ChevronsUp,
  ChevronsDown,
  Boxes,
  CheckCircle2,
  ChevronRight,
  CircleAlert,
  FileArchive,
  FolderOpen,
  Gamepad2,
  Globe2,
  HardDrive,
  Layers3,
  LibraryBig,
  PackagePlus,
  Pencil,
  Trash2,
  Play,
  Plus,
  Power,
  RefreshCw,
  Settings2,
  ShieldCheck,
  SlidersHorizontal,
  TriangleAlert,
  DownloadCloud,
  X,
} from "lucide-react";
import { PRODUCT_NAME } from "./branding";
import { ModArtwork, ModDetailPanel, ModGameBadges, useModPresentation, useVisibleMod } from "./ModPresentation";
import { gameLabels } from "./gameLabels";
import { GlobalSearch } from "./GlobalSearch";
import { searchTargetKey, type SearchTarget } from "./localSearch";
import { profilePreviewKey } from "./profilePreviewKey";
import { PreviewPagination } from "./PreviewPagination";
import { ImportProgressPanel, isImportCancelled, useImportOperation } from "./importOperation";
import { sourceImportState } from "./sourceImportState";
import { RepositoryModSummary } from "./RepositoryModSummary";
import moogleLogo from "./assets/logo-mw.png";
import { libraryGames, parseActiveView, type ActiveView, type LibraryCollection } from "./navigation";
import { compatibleVariant, modsForGame, profilesUsingRelease } from "./gameScope";
import { ModProfileActions, ProfileModPicker } from "./ModProfileActions";
import { chosenGameProfile, gameProfileStorageKey, profilesForGame, readGameProfileChoices, seedGameProfileChoices, type GameProfileChoices } from "./gameProfiles";
import { GameProfilePicker } from "./ProfileLaunch";
import { ProfilePlay } from "./ProfilePlay";
import { ProfileInstallation } from "./ProfileInstallation";
import { KhMelonMixLibraryGames, KhMelonMixPanel } from "./KhMelonMixPanel";
import {
  availableKhMelonMixGames,
  isKhMelonMixGame,
  khMelonMixLaunchId,
  khMelonMixProduct,
} from "./khMelonMixGames";
import type { ModMoveDirection } from "./modOrder";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import {
  activateModProfile,
  assignModToProfile,
  chooseInstallationRoot,
  chooseModPackage,
  createModProfile,
  renameModProfile,
  deleteModProfile,
  discoverInstallations,
  downloadExternalSource,
  importModPackage,
  inspectLegacyArchiveSource,
  inspectLegacyArchiveUrlSource,
  inspectLocalPakSource,
  importLocalPakSource,
  inspectRepositorySource,
  importReviewedRepository,
  loadModLibrary,
  loadProfileState,
  getKhMelonMixStatus,
  launchKhMelonMix,
  moveProfileMod,
  previewProfilePlan,
  readPreviewPage,
  removeModPackage,
  unassignModFromProfile,
  resolveModProfile,
  setProfileModEnabled,
  setProfileModOptionEnabled,
  validateManualInstallation,
  validateRepositoryLua,
  type LuaCheck,
} from "./api";
import type {
  DiscoveryResponse,
  ExternalDownloadResponse,
  RepositoryReview,
  PakSourceReview,
  InstallationCandidate,
  ModSummary,
  PatchOperationPreview,
  PatchPlanPreview,
  ProfileState,
  ProfileSummary,
  ResolutionIssue,
  ResolutionReport,
  ProductSlot,
  ProfileProduct,
  KhMelonMixStatus,
} from "./types";
import { useControllerNavigation } from "./useControllerNavigation";
import {
  checkForClientUpdate,
  downloadPercent,
  installClientUpdate,
  type ClientUpdateInfo,
  type DownloadProgress,
} from "./updates";
import {
  classifyExternalUrl,
  gameHintForSource,
  isLegacyArchiveKind,
  type ExternalSourceReview,
} from "./externalSources";

const emptyProfileState: ProfileState = {
  activeProfile: null,
  profiles: [],
};

const shortGameLabels: Record<string, string> = {
  "kh1-final-mix": "KH I",
  "kh-re-chain-of-memories": "Re:CoM",
  "kh2-final-mix": "KH II",
  "kh-birth-by-sleep-final-mix": "BBS",
  "kh-dream-drop-distance-hd": "DDD",
  "kh-0.2-birth-by-sleep": "0.2",
  "kh3-remind": "KH III",
  "kh-358-2-days": "Days",
  "kh-recoded": "Re:coded",
};

function initialView(): ActiveView {
  return parseActiveView(
    new URLSearchParams(window.location.search).get("preview-view"),
  );
}

function App() {
  const importOperation = useImportOperation();
  const { locale, setPreference } = useLocale();
  const [activeView, setActiveView] = useState<ActiveView>(initialView);
  const [libraryCollection, setLibraryCollection] = useState<LibraryCollection>("all");
  const [data, setData] = useState<DiscoveryResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [busyProduct, setBusyProduct] = useState<string | null>(null);
  const [launchingGame, setLaunchingGame] = useState<string | null>(null);
  const [khMelonMixStatus, setKhMelonMixStatus] = useState<KhMelonMixStatus | null>(null);
  const launchLock = useRef(false);
  const [gameProfileChoices, setGameProfileChoices] = useState<GameProfileChoices>(() => {
    try { return readGameProfileChoices(localStorage.getItem(gameProfileStorageKey)); }
    catch { return {}; }
  });
  const [pendingLaunch, setPendingLaunch] = useState<{ product: ProductSlot; gameId: string; root: string; profile: ProfileSummary | null } | null>(null);
  const [installationTarget, setInstallationTarget] = useState<{ root: string; profile: ProfileSummary | null } | null>(null);
  const [selectedGame, setSelectedGame] = useState("all");
  const [importing, setImporting] = useState(false);
  const [sourceUrl, setSourceUrl] = useState("");
  const [sourceReview, setSourceReview] =
    useState<ExternalSourceReview | null>(null);
  const [sourceError, setSourceError] = useState<string | null>(null);
  const [riskAccepted, setRiskAccepted] = useState(false);
  const [sourceDownloading, setSourceDownloading] = useState(false);
  const [sourceDownload, setSourceDownload] =
    useState<ExternalDownloadResponse | null>(null);
  const [repositoryReview, setRepositoryReview] = useState<RepositoryReview | null>(null);
  const [localPakReview, setLocalPakReview] = useState<PakSourceReview | null>(null);
  const [sourceLocalPath, setSourceLocalPath] = useState<string | null>(null);
  const [sourceGame, setSourceGame] = useState("");
  const sourceImport = sourceImportState({
    kind: sourceReview?.kind ?? null, review: repositoryReview, game: sourceGame,
    riskAccepted, downloading: sourceDownloading, operationActive: !!importOperation.progress,
    imported: sourceDownload?.state === "imported",
  });
  const [luaChecks, setLuaChecks] = useState<LuaCheck[] | null>(null);
  const [mods, setMods] = useState<ModSummary[]>([]);
  const [focusedMod, setFocusedMod] = useState<string | null>(null);
  const [profileState, setProfileState] =
    useState<ProfileState>(emptyProfileState);
  const [profileBusy, setProfileBusy] = useState(false);
  const profileWriteLock = useRef(false);
  const [modAction, setModAction] = useState<{ kind: "assign" | "remove"; mod: ModSummary } | null>(null);
  const [modActionError, setModActionError] = useState<string | null>(null);
  const [profileModTargetId, setProfileModTargetId] = useState<string | null>(null);
  const [clientUpdate, setClientUpdate] = useState<ClientUpdateInfo | null>(null);
  const [updateProgress, setUpdateProgress] = useState<DownloadProgress | null>(null);
  const [updating, setUpdating] = useState(false);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const goBack = useCallback(() => {
    const installClose = document.querySelector<HTMLButtonElement>("[data-close-installation]");
    if (installClose) { installClose.click(); return; }
    const searchClose = document.querySelector<HTMLButtonElement>("[data-close-search]");
    if (searchClose) { searchClose.click(); return; }
    if (document.querySelector("[data-background-installation]")) return;
    if (profileModTargetId) { if (!profileWriteLock.current) setProfileModTargetId(null); return; }
    if (modAction) { if (!profileWriteLock.current) setModAction(null); return; }
    if (pendingLaunch) { setPendingLaunch(null); return; }
    const pickerClose = document.querySelector<HTMLButtonElement>("[data-close-profile-picker]");
    if (pickerClose) { pickerClose.click(); return; }
    if (error) {
      setError(null);
      return;
    }
    setActiveView("library");
    requestAnimationFrame(() => {
      document
        .querySelector<HTMLButtonElement>("[data-controller-home]")
        ?.focus();
      document.querySelector<HTMLElement>(".content")?.scrollTo({ top: 0 });
    });
  }, [error, pendingLaunch, modAction, profileModTargetId]);
  const controllerConnected = useControllerNavigation(goBack);

  const refresh = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setData(await discoverInstallations());
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
    void loadModLibrary()
      .then(setMods)
      .catch((reason: unknown) =>
        setError(reason instanceof Error ? reason.message : String(reason)),
      );
    void loadProfileState()
      .then((state) => {
        setProfileState(state);
        setGameProfileChoices((choices) => seedGameProfileChoices(choices, state.profiles, state.activeProfile));
      })
      .catch((reason: unknown) =>
        setError(reason instanceof Error ? reason.message : String(reason)),
      );
  }, [refresh]);

  useEffect(() => {
    if (
      import.meta.env.DEV &&
      new URLSearchParams(window.location.search).has("preview-update")
    ) {
      setClientUpdate({
        currentVersion: "0.1.0",
        version: "0.1.42",
        notes: t("Mejoras de compatibilidad, estabilidad y navegación con mando."),
        date: "2026-08-29T00:00:00Z",
      });
      return;
    }

    let cancelled = false;
    void checkForClientUpdate()
      .then((update) => {
        if (!cancelled) setClientUpdate(update);
      })
      .catch(() => {
        // Development builds may intentionally have no updater endpoint.
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!import.meta.env.DEV) {
      return;
    }
    const previewSource = new URLSearchParams(window.location.search).get("preview-source");
    if (previewSource === "git") {
      const previewUrl = "https://example.org/community/sample-mod";
      setSourceUrl(previewUrl);
      setSourceReview(classifyExternalUrl(previewUrl));
      setRiskAccepted(true);
      return;
    }
    if (previewSource !== "pak") return;
    const previewUrl = "https://mods.example/kh3-community-mod.pak";
    setSourceUrl(previewUrl);
    setSourceReview(classifyExternalUrl(previewUrl));
    setRiskAccepted(true);
    setSourceDownload({
      kind: "unreal-pak",
      state: "imported",
      path: "C:\\Moogle Workshop\\packages\\a84f…9c21.khmod",
      sha256: "a84f5c019ac95d1b1f72cfe428af47ab7bcb9d7ec876b1de74c22f0e9c219c21",
      size: 48_318_464,
      reused: false,
      verified: true,
      importedMod: null,
      importedDependencies: [],
    });
  }, []);

  async function installAvailableUpdate() {
    setUpdating(true);
    setUpdateError(null);
    try {
      await installClientUpdate(setUpdateProgress);
    } catch (reason) {
      setUpdateError(reason instanceof Error ? reason.message : String(reason));
      setUpdating(false);
    }
  }

  const openView = useCallback((view: ActiveView) => {
    setActiveView(view);
    requestAnimationFrame(() => {
      document.querySelector<HTMLElement>(".content")?.scrollTo({ top: 0 });
      document.querySelector<HTMLElement>(".page-view")?.focus();
    });
  }, []);

  function openLibrary(collection: LibraryCollection = "all") {
    setLibraryCollection(collection);
    openView("library");
  }

  function navigateSearch(target: SearchTarget) {
    if (target.kind === "game") {
      openLibrary(target.productId);
    } else if (target.kind === "mod") {
      setSelectedGame("all");
      setFocusedMod(target.modId + "@" + target.version);
      openView("mods");
    } else {
      setSelectedGame(target.gameId ?? "all");
      openView("profiles");
    }
    requestAnimationFrame(() => {
      const element = Array.from(document.querySelectorAll<HTMLElement>("[data-search-target]"))
        .find((item) => item.dataset.searchTarget === searchTargetKey(target));
      const focus = element?.querySelector<HTMLElement>("button:not([disabled])") ?? element;
      focus?.focus({ preventScroll: true });
      element?.scrollIntoView({ block: "center", inline: "nearest" });
    });
  }

  function reviewExternalSource(url = sourceUrl) {
    setLuaChecks(null);
    setSourceError(null);
    setSourceReview(null);
    setRiskAccepted(false);
    setSourceDownload(null);
    setRepositoryReview(null);
    setLocalPakReview(null);
    setSourceLocalPath(null);
    setSourceGame("");
    try {
      const review = classifyExternalUrl(url);
      setSourceUrl(review.normalizedUrl);
      setSourceReview(review);
      document.getElementById("source-review")?.scrollIntoView({
        behavior: "smooth",
        block: "center",
      });
    } catch (reason) {
      setSourceError(reason instanceof Error ? reason.message : String(reason));
    }
  }

  async function downloadReviewedSource() {
    if (!sourceReview || sourceImport.disabled) return;
    setSourceDownloading(true);
    setSourceError(null);
    setSourceDownload(null);
    try {
      if ((sourceReview.kind === "git-repository" || isLegacyArchiveKind(sourceReview.kind)) && !repositoryReview) {
        const reviewed = await importOperation.run((operation) => sourceReview.kind === "git-repository"
          ? inspectRepositorySource(sourceReview.normalizedUrl, riskAccepted, operation)
          : inspectLegacyArchiveUrlSource(sourceReview.normalizedUrl, riskAccepted, operation));
        setRepositoryReview(reviewed);
        setSourceGame(reviewed.detectedGame ?? "");
        return;
      }
      const downloaded = await importOperation.run((operation) => repositoryReview
        ? importReviewedRepository(repositoryReview.token, sourceGame || null, riskAccepted, operation)
        : localPakReview && sourceLocalPath
          ? importLocalPakSource(
              sourceLocalPath,
              localPakReview.sourceSha256,
              sourceGame,
              riskAccepted,
              operation,
            )
        : downloadExternalSource(
            sourceReview.normalizedUrl,
            sourceReview.kind === "unreal-pak" ? sourceGame || null : null,
            riskAccepted,
            operation,
          ));
      setSourceDownload(downloaded);
      const imported = downloaded.importedMod;
      if (imported) {
        await acceptImportedMod(imported, downloaded.importedDependencies);
      }
    } catch (reason) {
      if (!isImportCancelled(reason)) setSourceError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSourceDownloading(false);
    }
  }

  async function checkRepositoryLua() {
    if (!repositoryReview) return;
    setSourceError(null);
    setLuaChecks(null);
    try {
      setLuaChecks(await importOperation.run((operation) => validateRepositoryLua(repositoryReview.token, operation)));
    } catch (reason) {
      if (!isImportCancelled(reason)) setSourceError(reason instanceof Error ? reason.message : String(reason));
    }
  }

  async function selectManualRoot(product: ProductSlot) {
    setBusyProduct(product.id);
    setError(null);
    try {
      const root = await chooseInstallationRoot();
      if (!root) {
        return;
      }
      const result = await validateManualInstallation(product.id, root);
      const manual: InstallationCandidate = {
        store: "Manual",
        version: t("Selección local"),
        root: result.root,
        validation: result.validation,
      };
      setData((current) => {
        if (!current) {
          return current;
        }
        const products = current.products.map((slot) =>
          slot.id === product.id
            ? {
                ...slot,
                installations: [
                  ...slot.installations.filter(
                    (installation) => installation.store !== "Manual",
                  ),
                  manual,
                ],
              }
            : slot,
        );
        return {
          ...current,
          detectedCount: products.filter(
            (slot) => slot.installations.length > 0,
          ).length,
          products,
        };
      });
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusyProduct(null);
    }
  }

  function rememberGameProfile(gameId: string, profileId: string | null) {
    setGameProfileChoices((current) => ({ ...current, [gameId]: profileId }));
  }

  function profileForGame(product: ProfileProduct, gameId: string) {
    return chosenGameProfile(profilesForGame(profileState.profiles, product, gameId), gameProfileChoices, gameId);
  }

  useEffect(() => {
    try { localStorage.setItem(gameProfileStorageKey, JSON.stringify(gameProfileChoices)); }
    catch { /* The choice still works for this session if storage is unavailable. */ }
  }, [gameProfileChoices]);

  function requestGameLaunch(product: ProductSlot, gameId: string, profile: ProfileSummary | null) {
    if (launchLock.current || profileBusy || pendingLaunch) return;
    void launchProduct(product, gameId, profile?.id ?? null);
  }

  async function launchProduct(product: ProductSlot, gameId: string, profileId: string | null) {
    if (launchLock.current || profileBusy || pendingLaunch) return;
    const installation = preferredInstallation(product);
    if (!installation) {
      setError(t("Configura y valida primero la instalación de esta colección"));
      return;
    }
    launchLock.current = true;
    setLaunchingGame(gameId);
    setError(null);
    try {
      let selected: ProfileSummary | null = null;
      if (profileId) {
        // Re-read the selection; the native Play job validates it again before applying.
        const latest = await loadProfileState();
        selected = profilesForGame(latest.profiles, product, gameId).find((item) => item.id === profileId) ?? null;
        if (!selected) {
          throw new Error(t("El perfil ya no está disponible para este juego. Elige otro."));
        }
        setProfileState(await activateModProfile(profileId));
        rememberGameProfile(gameId, profileId);
      }
      setPendingLaunch({ product, gameId, root: installation.root, profile: selected });
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      launchLock.current = false;
      setLaunchingGame(null);
    }
  }

  async function launchDsGame(gameId: string, profileId: string | null) {
    if (launchLock.current || profileBusy || pendingLaunch) return;
    const launchId = khMelonMixLaunchId(gameId);
    if (!launchId) {
      setError(t("Este juego no se puede iniciar con KHMelonMix"));
      return;
    }
    launchLock.current = true;
    setLaunchingGame(gameId);
    setError(null);
    try {
      if (profileId) {
        const latest = await loadProfileState();
        const selected = profilesForGame(latest.profiles, khMelonMixProduct, gameId)
          .find((profile) => profile.id === profileId);
        if (!selected) throw new Error(t("El perfil ya no está disponible para este juego. Elige otro."));
        setProfileState(await activateModProfile(profileId));
        rememberGameProfile(gameId, profileId);
      }
      await launchKhMelonMix(launchId);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      launchLock.current = false;
      setLaunchingGame(null);
    }
  }

  async function acceptImportedMod(summary: ModSummary, related: ModSummary[] = []) {
    const imported = [...related, summary];
    setMods((current) => [
      ...current.filter((item) => !imported.some(
        (candidate) => candidate.id === item.id && candidate.version === item.version,
      )),
      ...imported,
    ]);
    try {
      const state = await loadProfileState();
      setProfileState(state);
      const prepared = state.profiles.find((profile) => profile.id === summary.autoProfileId);
      if (prepared?.gameId) {
        rememberGameProfile(prepared.gameId, prepared.id);
      } else {
        setModActionError(null);
        setModAction({ kind: "assign", mod: summary });
      }
    } catch {
      setError(t("El mod se importó, pero no se pudieron actualizar los perfiles. Reinicia la aplicación."));
    }
  }

  async function importMod() {
    setImporting(true);
    setError(null);
    try {
      const path = await chooseModPackage();
      if (!path) {
        return;
      }
      const lowerPath = path.toLowerCase();
      if (lowerPath.endsWith(".pak") || lowerPath.endsWith(".zip")) {
        try {
          const pakReview = await importOperation.run((operation) =>
            inspectLocalPakSource(path, operation));
          setSourceUrl(path);
          setSourceLocalPath(path);
          setSourceReview({
            normalizedUrl: path,
            kind: "unreal-pak",
            label: pakReview.files.length > 1
              ? "Local Unreal Engine PAK bundle"
              : "Local Unreal Engine PAK",
            readiness: "ready",
          });
          setLocalPakReview(pakReview);
          setRepositoryReview(null);
          setSourceGame("");
          setRiskAccepted(false);
          setSourceDownload(null);
          setSourceError(null);
          setLuaChecks(null);
          openView("source");
          return;
        } catch (reason) {
          if (!lowerPath.endsWith(".zip") || isImportCancelled(reason)) throw reason;
        }
      }
      if ([".zip", ".kh1pcpatch", ".kh2pcpatch", ".compcpatch", ".bbspcpatch", ".dddpcpatch"]
        .some((extension) => lowerPath.endsWith(extension))) {
        const reviewed = await importOperation.run((operation) =>
          inspectLegacyArchiveSource(path, operation));
        setSourceUrl(path);
        setSourceLocalPath(path);
        setSourceReview({
          normalizedUrl: path,
          kind: "legacy-archive",
          label: lowerPath.endsWith(".zip")
            ? "Local legacy mod ZIP"
            : "Local KHPCPatchManager archive",
          readiness: "translator-required",
        });
        setRepositoryReview(reviewed);
        setLocalPakReview(null);
        setSourceGame(reviewed.detectedGame ?? "");
        setRiskAccepted(false);
        setSourceDownload(null);
        setSourceError(null);
        setLuaChecks(null);
        openView("source");
        return;
      }
      const summary = await importOperation.run((operation) => importModPackage(path, operation));
      await acceptImportedMod(summary);
    } catch (reason) {
      if (!isImportCancelled(reason)) setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setImporting(false);
    }
  }

  async function openModAction(kind: "assign" | "remove", mod: ModSummary) {
    if (profileWriteLock.current || launchLock.current) return;
    profileWriteLock.current = true;
    setProfileBusy(true);
    setError(null);
    setModActionError(null);
    try {
      setProfileState(await loadProfileState());
      setModAction({ kind, mod });
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      profileWriteLock.current = false;
      setProfileBusy(false);
    }
  }

  async function removeMod(mod: ModSummary) {
    if (profileWriteLock.current || launchLock.current) return;
    profileWriteLock.current = true;
    setProfileBusy(true);
    setModActionError(null);
    setError(null);
    try {
      const result = await removeModPackage(mod.id, mod.version,
        profilesUsingRelease(profileState.profiles, mod).map((profile) => profile.id));
      setMods(result.mods);
      setProfileState(result.profiles);
      setModAction(null);
    } catch (reason) {
      setModActionError(reason instanceof Error ? reason.message : String(reason));
      try { setProfileState(await loadProfileState()); } catch { /* Keep the original error. */ }
    } finally {
      profileWriteLock.current = false;
      setProfileBusy(false);
    }
  }

  async function changeProfiles(action: () => Promise<ProfileState>) {
    if (launchLock.current || profileWriteLock.current) return;
    profileWriteLock.current = true;
    setProfileBusy(true);
    setModActionError(null);
    setError(null);
    try {
      setProfileState(await action());
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
      if (modAction || profileModTargetId) setModActionError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      profileWriteLock.current = false;
      setProfileBusy(false);
    }
  }

  function addModToProfile(mod: ModSummary, profile: ProfileSummary) {
    const variant = compatibleVariant(mod, profile);
    if (!variant) {
      setError(t("Este mod no contiene una variante compatible con el perfil"));
      return;
    }
    void changeProfiles(() =>
      assignModToProfile(
        profile.id,
        mod.id,
        mod.version,
        variant.id,
      ),
    );
  }

  const visibleMods = modsForGame(mods, selectedGame);
  const profileModTarget = profileState.profiles.find((profile) => profile.id === profileModTargetId);
  const detailMod = visibleMods.find((mod) => focusedMod === mod.id + "@" + mod.version) ?? visibleMods[0];
  const visibleProfiles = profileState.profiles.filter(
    (profile) => selectedGame === "all" || profile.gameId === selectedGame,
  );
  const khCollection = data?.products.find((product) => product.id === "kh-1.5-2.5");
  const khCollectionRoot = khCollection
    ? preferredInstallation(khCollection)?.root ?? null
    : null;
  const khMelonMixGames = availableKhMelonMixGames(khMelonMixStatus);
  const profileProducts: ProfileProduct[] = [
    ...(data?.products ?? []),
    ...(khMelonMixGames.length ? [khMelonMixProduct] : []),
  ];
  const selectedProduct = profileProducts.find((product) => product.games.includes(selectedGame));

  useEffect(() => {
    let cancelled = false;
    void getKhMelonMixStatus(khCollectionRoot).then((status) => {
      if (!cancelled) setKhMelonMixStatus(status);
    }).catch((reason: unknown) => {
      if (!cancelled) setError(reason instanceof Error ? reason.message : String(reason));
    });
    return () => { cancelled = true; };
  }, [khCollectionRoot]);

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <img className="brand-mark" src={moogleLogo} alt="" />
          <div>
            <strong>{PRODUCT_NAME}</strong>
            <span>{t("Gestor de mods KH no oficial")}</span>
          </div>
        </div>

        <nav className="primary-nav" aria-label={t("Navegación principal")}>
          <button
            className={"nav-item " + (activeView === "library" ? "active" : "")}
            aria-current={activeView === "library" ? "page" : undefined}
            type="button"
            data-controller-home
            onClick={() => openLibrary()}
          >
            <LibraryBig size={18} />
            {t("Biblioteca")}
          </button>
          <button
            className={"nav-item " + (activeView === "source" ? "active" : "")}
            aria-current={activeView === "source" ? "page" : undefined}
            type="button"
            onClick={() => openView("source")}
          >
            <Globe2 size={18} />
            {t("Añadir por URL")}
            <span className="nav-count">+</span>
          </button>
          <button
            className={"nav-item " + (activeView === "mods" ? "active" : "")}
            aria-current={activeView === "mods" ? "page" : undefined}
            type="button"
            onClick={() => openView("mods")}
          >
            <Boxes size={18} />
            {t("Mis mods")}
            <span className="nav-count">{mods.length}</span>
          </button>
          <button
            className={"nav-item " + (activeView === "profiles" ? "active" : "")}
            aria-current={activeView === "profiles" ? "page" : undefined}
            type="button"
            onClick={() => openView("profiles")}
          >
            <SlidersHorizontal size={18} />
            {t("Perfiles")}
            <span className="nav-count">{profileState.profiles.length}</span>
          </button>
        </nav>

        <div className="sidebar-footer">
          <div className="safety-note">
            <ShieldCheck size={18} />
            <div>
              <strong>{t("Modo seguro")}</strong>
              <span>{t("Instalación con confirmación y recuperación")}</span>
            </div>
          </div>
          <button
            className={"nav-item settings " + (activeView === "settings" ? "active" : "")}
            aria-current={activeView === "settings" ? "page" : undefined}
            type="button"
            onClick={() => openView("settings")}
          >
            <Settings2 size={18} />
            {t("Ajustes")}
          </button>
        </div>
      </aside>

      <main className="content">
        <header className="topbar">
          <GlobalSearch products={data?.products ?? []} mods={mods} profiles={profileState.profiles} onNavigate={navigateSearch} />
          <div className="topbar-actions">
            <span
              className={
                "controller-badge " + (controllerConnected ? "connected" : "")
              }
              aria-live="polite"
            >
              <Gamepad2 size={14} />
              {controllerConnected ? t("Mando conectado") : t("Mando listo")}
            </span>
            <button
              className="icon-button"
              type="button"
              onClick={() => void refresh()}
              disabled={loading}
              aria-label={t("Volver a detectar instalaciones")}
              title={t("Volver a detectar")}
            >
              <RefreshCw className={loading ? "spinning" : ""} size={18} />
            </button>
          </div>
        </header>

        <div className="page page-view" tabIndex={-1}>
          {importOperation.progress && <ImportProgressPanel
            progress={importOperation.progress}
            cancelling={importOperation.cancelling}
            cancel={importOperation.cancel}
          />}
          {importOperation.notice && <p className="operation-notice" role="status">{importOperation.notice}</p>}
          {clientUpdate && (
            <UpdateBanner
              update={clientUpdate}
              progress={updateProgress}
              busy={updating}
              error={updateError}
              onInstall={() => void installAvailableUpdate()}
            />
          )}
          {activeView === "library" && (
            <>
          <section className="library-section" aria-label={t("Juegos individuales")}>
            <div className="section-heading library-heading">
              <h1>{t("Biblioteca")}</h1>
              <button
                type="button"
                className="secondary-button"
                onClick={() => openView("settings")}
              >
                <Settings2 size={16} />
                {t("Instalaciones")}
              </button>
            </div>
            <div className="game-filter collection-filter" role="group" aria-label={t("Filtrar por colección")}>
              <button type="button" aria-pressed={libraryCollection === "all"} onClick={() => setLibraryCollection("all")}>
                {t("Todas las colecciones")}
              </button>
              {data?.products.map((product) => (
                <button key={product.id} type="button" aria-pressed={libraryCollection === product.id}
                  onClick={() => setLibraryCollection(product.id)}>
                  {shortProductName(product.id)}
                </button>
              ))}
              {khMelonMixGames.map((gameId) => (
                <button key={gameId} type="button" aria-pressed={libraryCollection === gameId}
                  onClick={() => setLibraryCollection(gameId as LibraryCollection)}>
                  {shortGameLabels[gameId] ?? gameId}
                </button>
              ))}
            </div>
            <div className="library-games" aria-busy={loading}>
              {libraryGames(data?.products ?? [], libraryCollection).map(({ product, index, gameId }) => {
                const installation = preferredInstallation(product);
                const gameProfiles = profilesForGame(profileState.profiles, product, gameId);
                const launchProfile = profileForGame(product, gameId);
                return (
                  <article className={"library-game product-" + (index + 1)} key={gameId}
                    data-search-target={searchTargetKey({ kind: "game", gameId, productId: product.id })}>
                    <div className="library-game-mark">
                      <span>{shortGameLabels[gameId] ?? gameId}</span>
                    </div>
                    <div className="library-game-copy">
                      <span>{shortProductName(product.id)}</span>
                      <strong>{gameLabels[gameId] ?? gameId}</strong>
                      <small>
                        {installation
                          ? installation.store + t(" · instalación validada")
                          : t("Instalación no configurada")}
                      </small>
                    </div>
                    <GameProfilePicker gameName={gameLabels[gameId] ?? gameId}
                      profiles={gameProfiles} selected={launchProfile} disabled={profileBusy || launchingGame !== null || pendingLaunch !== null}
                      onSelect={(id) => rememberGameProfile(gameId, id)} />
                    <div className="library-game-actions">
                      <button
                        type="button"
                        className="secondary-button"
                        onClick={() => {
                          setSelectedGame(gameId);
                          openView("mods");
                        }}
                      >
                        <Boxes size={16} />
                        Mods
                      </button>
                      <button
                        type="button"
                        className="play-button"
                        onClick={() =>
                          installation
                            ? requestGameLaunch(product, gameId, launchProfile)
                            : openView("settings")
                        }
                        disabled={launchingGame !== null || profileBusy || pendingLaunch !== null}
                      >
                        {launchingGame === gameId ? (
                          <RefreshCw className="spinning" size={16} />
                        ) : installation ? (
                          <Play size={16} fill="currentColor" />
                        ) : (
                          <Settings2 size={16} />
                        )}
                        {installation ? t("Jugar") : t("Configurar")}
                      </button>
                    </div>
                  </article>
                );
              })}
            </div>
          </section>

          {(libraryCollection === "all" || isKhMelonMixGame(libraryCollection)) && (
            <KhMelonMixLibraryGames
              status={khMelonMixStatus}
              profiles={profileState.profiles}
              selectedGame={isKhMelonMixGame(libraryCollection) ? libraryCollection : null}
              selectedProfile={(gameId) => profileForGame(khMelonMixProduct, gameId)}
              launchingGame={pendingLaunch ? "profile-preparation" : launchingGame}
              onSelectProfile={rememberGameProfile}
              onPlay={(gameId, profileId) => void launchDsGame(gameId, profileId)}
              onConfigure={() => openView("settings")}
            />
          )}

          <section className="library-overview" aria-label={t("Resumen de la biblioteca")}>
            <button type="button" onClick={() => openView("profiles")}>
              <SlidersHorizontal size={20} />
              <span>
                <small>{t("Perfiles")}</small>
                <strong>{t("{count} perfiles", { count: profileState.profiles.length })}</strong>
              </span>
              <ChevronRight size={18} />
            </button>
            <button type="button" onClick={() => openView("mods")}>
              <Boxes size={20} />
              <span>
                <small>{t("Biblioteca de mods")}</small>
                <strong>{mods.length === 1 ? t("1 mod importado") : mods.length + t(" mods importados")}</strong>
              </span>
              <ChevronRight size={18} />
            </button>
          </section>
            </>
          )}

          {activeView === "source" && (
          <section className="browse-section" id="browse">
            <div className="section-heading browse-heading">
              <div>
                <div className="eyebrow">
                  <Globe2 size={15} />
                  {t("Fuente comunitaria externa")}
                </div>
                <h2>{t("Añadir un mod mediante URL")}</h2>
                <p>
                  {t("Pega cualquier repositorio Git HTTPS o un enlace directo a un formato reconocido. No existe ningún catálogo remoto integrado.")}
                </p>
              </div>
              <span className="origin-badge">{t("Entrada manual")}</span>
            </div>

            <div className="external-warning" role="note">
              <TriangleAlert size={21} />
              <div>
                <strong>{t("Contenido externo no verificado")}</strong>
                <span>
                  {t("Estos mods no están publicados ni revisados por Moogle Workshop. Conserva el enlace y autor originales e instala bajo tu responsabilidad.")}
                </span>
              </div>
              <span className="origin-badge">{t("Externo")}</span>
            </div>

            <div className="source-review" id="source-review">
              <div className="source-review-copy">
                <span className="source-step">{t("Añadir mediante URL")}</span>
                <strong>{t("Analiza primero el origen y el formato")}</strong>
                <p>
                  {t("Admite HTTPS, owner/repositorio, .khmod, .pak de KH3 y los cinco formatos de KHPCPatchManager.")}
                </p>
              </div>
              <div className="source-input-row">
                <label>
                  <span className="sr-only">{t("URL externa del mod")}</span>
                  <input
                    value={sourceUrl}
                    disabled={sourceDownloading || !!importOperation.progress}
                    onChange={(event) => {
                      setSourceUrl(event.target.value);
                      setSourceReview(null);
                      setRiskAccepted(false);
                      setSourceDownload(null);
                      setRepositoryReview(null);
                      setLocalPakReview(null);
                      setSourceLocalPath(null);
                      setLuaChecks(null);
                      setSourceGame("");
                      setSourceError(null);
                    }}
                    placeholder={t("https://… o Autor/Repositorio")}
                  />
                </label>
                <button
                  type="button"
                  className="primary-button"
                  onClick={() => reviewExternalSource()}
                  disabled={!sourceUrl.trim() || sourceDownloading || !!importOperation.progress}
                >
                  {t("Analizar URL")}
                </button>
              </div>
              {sourceError && (
                <span className="source-error" role="alert">
                  {t(sourceError)}
                </span>
              )}
              {sourceReview && (
                <div className="source-result">
                  <div className="source-origin">
                    <CheckCircle2 size={18} />
                    <span>
                      <strong>{t(sourceReview.label)}</strong>
                      <small>{sourceReview.normalizedUrl}</small>
                    </span>
                  </div>
                  <span className={`readiness ${sourceReview.readiness}`}>
                    {sourceReview.readiness === "ready"
                      ? t("Formato reconocido")
                      : sourceReview.readiness === "translator-required"
                        ? repositoryReview
                          ? t("Manifiesto leído")
                          : t("YAML pendiente de leer")
                        : t("Necesita adaptador de juego")}
                  </span>
                  <label className="risk-check">
                    <input
                      type="checkbox"
                      checked={riskAccepted}
                      disabled={sourceDownloading}
                      onChange={(event) => setRiskAccepted(event.target.checked)}
                    />
                    {t("Entiendo que es contenido externo no verificado y que lo añado bajo mi responsabilidad.")}
                  </label>
                  <div className="source-game-panel" aria-live="polite">
                    {repositoryReview && <RepositoryModSummary key={repositoryReview.token} review={repositoryReview} />}
                    <span className="source-step">{t("Juego de destino")}</span>
                    {sourceReview.kind === "git-repository" || isLegacyArchiveKind(sourceReview.kind) ? (
                      repositoryReview ? (
                        <>
                          {repositoryReview.detectedGame ? (
                            <strong>
                              {gameLabels[repositoryReview.detectedGame] ?? repositoryReview.detectedGame}
                            </strong>
                          ) : (
                            <>
                              <p>{repositoryReview.isCollection
                                ? t("Elige qué juego de la colección quieres importar. Solo se incluirán sus archivos.")
                                : t("Elige el juego de este mod.")}</p>
                              <GameFilter
                                products={data?.products ?? []}
                                gameIds={repositoryReview.isCollection ? repositoryReview.importableGames : undefined}
                                selected={sourceGame}
                                onChange={setSourceGame}
                                allowAll={false}
                                disabled={sourceDownloading}
                              />
                              {sourceGame && <p>{t("Elegido por ti:")} {gameLabels[sourceGame] ?? sourceGame}</p>}
                              {repositoryReview.disabledOptionalAssets > 0 && <p className="source-game-warning">
                                {t("Los recursos opcionales de la colección permanecen desactivados por defecto ({count}).", {
                                  count: repositoryReview.disabledOptionalAssets,
                                })}
                              </p>}
                            </>
                          )}
                          {!repositoryReview.canImport && <p id="source-import-blocked" className="source-game-warning">{t("Importación bloqueada: este mod requiere funciones todavía no disponibles. No hay ninguna importación en curso. Consulta los detalles de los archivos.")}</p>}
                          <RepositoryFiles key={repositoryReview.token} review={repositoryReview}
                            luaChecks={luaChecks} onCheckLua={() => void checkRepositoryLua()}
                            busy={!!importOperation.progress || sourceDownload?.state === "imported"} />
                        </>
                      ) : (
                        <p>{t("El juego se detectará al leer el mod.")}</p>
                      )
                    ) : sourceReview.kind === "unreal-pak" ? (
                      <>
                        {localPakReview && <PakSourceSummary review={localPakReview} />}
                        <p>{t("Elige el juego de este mod.")}</p>
                        <GameFilter
                          products={data?.products ?? []}
                          gameIds={["kh-0.2-birth-by-sleep", "kh3-remind"]}
                          selected={sourceGame}
                          onChange={setSourceGame}
                          allowAll={false}
                          disabled={sourceDownloading}
                        />
                        {sourceGame && <p>{t("Elegido por ti:")} {gameLabels[sourceGame] ?? sourceGame}</p>}
                      </>
                    ) : (
                      <p>
                        {gameHintForSource(sourceReview.kind)
                          ? t("Destino indicado por el formato: ") + (gameLabels[gameHintForSource(sourceReview.kind)!] ?? "") + t(". El contenido todavía debe verificarse.")
                          : t("El juego se leerá de las variantes de khmod.toml al descargar y verificar el paquete.")}
                      </p>
                    )}
                  </div>
                  {!repositoryReview && <p className="compatibility-gate">
                    {riskAccepted
                      ? sourceReview.kind === "git-repository" || isLegacyArchiveKind(sourceReview.kind)
                        ? repositoryReview
                          ? t("El contenido ya está revisado. Confirmar lo importará a la biblioteca sin modificar el juego.")
                          : t("La lectura inicial descarga el contenido con límites de tamaño. Todavía no lo añade a tu biblioteca.")
                        : sourceReview.kind === "khmod" || sourceReview.kind === "unreal-pak"
                          ? t("Listo para descargar, verificar íntegramente e importar a tu biblioteca.")
                          : t("Listo para descargar a cuarentena. No se escribirá nada en la instalación del juego.")
                      : t("Debes aceptar el aviso antes de descargar el contenido.")}
                  </p>}
                    <div className="source-actions">
                      <button
                        type="button"
                        className="primary-button"
                        disabled={sourceImport.disabled}
                        aria-busy={sourceImport.busy}
                        aria-describedby={sourceImport.unsupported ? "source-import-blocked" : undefined}
                        onClick={() => void downloadReviewedSource()}
                      >
                        {sourceImport.busy ? (
                          <RefreshCw className="spinning" size={16} />
                        ) : sourceImport.unsupported ? (
                          <TriangleAlert size={16} />
                        ) : (
                          <DownloadCloud size={16} />
                        )}
                        {sourceImport.unsupported && !sourceImport.busy
                          ? t("Importación no disponible")
                          : sourceReview.kind === "git-repository" || isLegacyArchiveKind(sourceReview.kind)
                            ? sourceDownloading
                              ? repositoryReview ? t("Importando…") : t("Leyendo mod…")
                              : repositoryReview ? t("Confirmar importación") : t("Leer mod.yml")
                            : sourceReview.kind === "khmod"
                            ? t("Descargar y verificar")
                            : sourceReview.kind === "unreal-pak"
                              ? t("Confirmar importación")
                              : t("Descargar a cuarentena")}
                      </button>
                      <small>
                        {t("HTTPS directo · sin redirecciones · límite por formato")}
                      </small>
                    </div>
                  {sourceDownload && (
                    <div className="quarantine-result" role="status">
                      <ShieldCheck size={18} />
                      <div>
                        <strong>
                          {sourceDownload.state === "imported"
                            ? t("Importado a la biblioteca · todavía no instalado")
                            : t("Archivo guardado en cuarentena")}
                        </strong>
                        {sourceDownload.importedMod && (
                          <span>
                            {t("Juegos:")} {[...new Set(sourceDownload.importedMod.variants.flatMap((variant) => variant.games))]
                              .map((game) => gameLabels[game] ?? game).join(", ")}
                          </span>
                        )}
                        {sourceDownload.importedDependencies.length > 0 && <span>
                          {t("{count} dependencias importadas junto con este mod.", {
                            count: sourceDownload.importedDependencies.length,
                          })}
                        </span>}
                        <span>
                          {formatBytes(sourceDownload.size)} · SHA-256 {sourceDownload.sha256.slice(0, 12)}…
                        </span>
                        <small>{sourceDownload.path}</small>
                      </div>
                      <span className="quarantine-state">
                        {sourceDownload.verified ? t("Verificado") : t("No instalado")}
                      </span>
                    </div>
                  )}
                </div>
              )}
            </div>
          </section>
          )}

          {error && (
            <div className="error-banner" role="alert">
              <CircleAlert size={19} />
              <span>{t(error)}</span>
              <button type="button" onClick={() => setError(null)}>
                {t("Cerrar")}
              </button>
            </div>
          )}

          {activeView === "settings" && (
          <>
          <section className="preferences-panel" aria-label={t("Idioma de la aplicación")}>
            <div>
              <h2><Globe2 size={20} /> {t("Idioma")}</h2>
              <p>{t("El idioma se detecta automáticamente. Puedes cambiarlo aquí; si no está disponible, se usa inglés.")}</p>
              <small>{t("Idioma actual: {language}", { language: localeNames[locale] })}</small>
            </div>
            <div className="game-filter" role="group" aria-label={t("Idioma de la aplicación")}>
              {availableLocales.map((choice) => (
                <button key={choice} type="button" lang={choice} aria-pressed={locale === choice}
                  onClick={() => setPreference(choice)}>
                  {localeNames[choice]}
                </button>
              ))}
            </div>
          </section>
          <div className="section-heading settings-heading">
            <div>
              <h2>{t("Instalaciones")}</h2>
              <p>{t("Steam, Epic y carpetas seleccionadas manualmente.")}</p>
            </div>
            <button
              className="secondary-button"
              type="button"
              onClick={() => void refresh()}
              disabled={loading}
            >
              <RefreshCw className={loading ? "spinning" : ""} size={16} />
              {t("Detectar de nuevo")}
            </button>
          </div>

          <section className="product-grid compact-grid" aria-busy={loading}>
            {loading && !data
              ? Array.from({ length: 3 }, (_, index) => (
                  <div className="product-card skeleton-card" key={index}>
                    <div className="skeleton art-skeleton" />
                    <div className="skeleton line wide" />
                    <div className="skeleton line" />
                    <div className="skeleton panel-skeleton" />
                  </div>
                ))
              : data?.products.map((product, index) => (
                  <ProductCard
                    key={product.id}
                    product={product}
                    index={index}
                    busy={busyProduct === product.id}
                    onSelect={() => void selectManualRoot(product)}
                    onManage={() => openLibrary(product.id)}
                  />
                ))}
          </section>
          <KhMelonMixPanel root={khCollectionRoot} onStatusChange={setKhMelonMixStatus} />
          </>
          )}

          {activeView === "mods" && (
          <section className="mods-section view-section" id="mods">
            <div className="section-heading mods-heading">
              <div>
                <h2>{t("Mods importados")}</h2>
                <p>
                  {t("Lectura segura de metadatos. El contenido no se extrae ni se instala.")}
                </p>
              </div>
              <button
                className="primary-button"
                type="button"
                onClick={() => void importMod()}
                disabled={importing || !!importOperation.progress || isKhMelonMixGame(selectedGame)}
              >
                {importing ? (
                  <RefreshCw className="spinning" size={16} />
                ) : (
                  <PackagePlus size={16} />
                )}
                {t("Importar paquete")}
              </button>
            </div>

            <GameFilter products={data?.products ?? []} extraGames={khMelonMixGames}
              selected={selectedGame} onChange={setSelectedGame} />
            {visibleMods.length ? (
              <div className="mods-browser">
              <div className="mod-list">
                {visibleMods.map((mod) => (
                  <ModRow
                    key={mod.path}
                    mod={mod}
                    selected={mod === detailMod}
                    onSelect={() => setFocusedMod(mod.id + "@" + mod.version)}
                    busy={profileBusy || launchingGame !== null || pendingLaunch !== null}
                    onAssign={() => void openModAction("assign", mod)}
                    onRemove={() => void openModAction("remove", mod)}
                  />
                ))}
              </div>
              <ModDetailPanel key={detailMod && JSON.stringify([detailMod.id, detailMod.version, detailMod.path])} mod={detailMod} />
              </div>
            ) : (
              <div className="empty-mods">
                <div className="empty-mod-icon">
                  <FileArchive size={23} />
                </div>
                <div>
                  <strong>{isKhMelonMixGame(selectedGame)
                    ? t("La compatibilidad con mods para estos juegos llegará más adelante.")
                    : selectedGame === "all" ? t("Aún no has importado mods") : t("No hay mods importados para este juego")}</strong>
                  <span>
                    {isKhMelonMixGame(selectedGame)
                      ? t("Puedes crear y elegir perfiles ahora; la instalación de mods se añadirá en una versión futura.")
                      : t("Abre un paquete .khmod o un ZIP tradicional para revisar su autor, juego y operaciones.")}
                  </span>
                </div>
                <button
                  className="secondary-button"
                  type="button"
                  onClick={() => void importMod()}
                  disabled={importing || !!importOperation.progress || isKhMelonMixGame(selectedGame)}
                >
                  {t("Seleccionar paquete")}
                </button>
              </div>
            )}
          </section>
          )}

          {activeView === "profiles" && (
          <section className="profiles-section view-section" id="profiles">
            <div className="section-heading profiles-heading">
              <div>
                <h2>{t("Perfiles")}</h2>
                <p>
                  {t("Activa o desactiva los mods y pulsa Jugar. Los cambios se aplicarán antes de iniciar el juego.")}
                </p>
              </div>
              <div className="profile-create-actions">
                  <button
                    className="secondary-button"
                    type="button"
                    disabled={profileBusy || !selectedProduct}
                    onClick={() =>
                      selectedProduct && void changeProfiles(async () => {
                        const state = await createModProfile(selectedProduct.id, selectedGame, gameLabels[selectedGame] ?? selectedGame);
                        if (state.activeProfile) rememberGameProfile(selectedGame, state.activeProfile);
                        return state;
                      })
                    }
                  >
                    <Plus size={15} />
                    {t("Crear perfil del juego seleccionado")}
                  </button>
              </div>
            </div>

            <GameFilter products={data?.products ?? []} extraGames={khMelonMixGames}
              selected={selectedGame} onChange={setSelectedGame} />
            {visibleProfiles.length ? (
              <div className="profile-grid">
                {visibleProfiles.map((profile) => (
                  <ProfileCard
                    key={profile.id}
                    profile={profile}
                    packages={mods}
                    active={profileProducts.some((product) =>
                      profileForGame(product, profile.gameId ?? "")?.id === profile.id)}
                    modsSupported={!isKhMelonMixGame(profile.gameId)}
                    onAddMods={() => {
                      if (isKhMelonMixGame(profile.gameId)) return;
                      setModActionError(null);
                      setProfileModTargetId(profile.id);
                      void changeProfiles(() => activateModProfile(profile.id));
                    }}
                    busy={profileBusy || launchingGame !== null || pendingLaunch !== null}
                    launching={launchingGame === profile.gameId}
                    canPlay={isKhMelonMixGame(profile.gameId)
                      ? khMelonMixGames.includes(profile.gameId ?? "")
                      : !!data?.products.some((product) =>
                        !!preferredInstallation(product) && profilesForGame([profile], product, profile.gameId ?? "").length > 0)}
                    onPlay={() => {
                      if (profile.gameId && isKhMelonMixGame(profile.gameId)) {
                        void launchDsGame(profile.gameId, profile.id);
                        return;
                      }
                      const product = data?.products.find((item) =>
                        profilesForGame([profile], item, profile.gameId ?? "").length > 0);
                      if (product && profile.gameId) requestGameLaunch(product, profile.gameId, profile);
                    }}
                    onRename={(name) => void changeProfiles(() => renameModProfile(profile.id, name))}
                    onRemoveMod={(modId) => void changeProfiles(() => unassignModFromProfile(profile.id, modId))}
                    onDelete={() => void changeProfiles(() => deleteModProfile(profile.id))}
                    onActivate={() =>
                      void changeProfiles(async () => {
                        const state = await activateModProfile(profile.id);
                        if (profile.gameId) rememberGameProfile(profile.gameId, profile.id);
                        return state;
                      })
                    }
                    onToggle={(modId, enabled) =>
                      void changeProfiles(() =>
                        setProfileModEnabled(profile.id, modId, enabled),
                      )
                    }
                    onToggleOption={(modId, optionId, enabled) =>
                      void changeProfiles(() =>
                        setProfileModOptionEnabled(profile.id, modId, optionId, enabled),
                      )
                    }
                    onMove={(modId, direction) =>
                      void changeProfiles(() =>
                        moveProfileMod(profile.id, modId, direction),
                      )
                    }
                  />
                ))}
              </div>
            ) : (
              <div className="empty-profiles">
                <SlidersHorizontal size={23} />
                <div>
                  <strong>{t("Crea tu primer perfil")}</strong>
                  <span>
                    {t("Elige un juego en el filtro superior. Podrás manejarlo con D-pad, A y B.")}
                  </span>
                </div>
              </div>
            )}
          </section>
          )}

          {activeView === "settings" && !!data?.warnings.length && (
            <details className="warning-panel">
              <summary>
                <CircleAlert size={17} />
                {data.warnings.length} {t("avisos de detección")}
              </summary>
              <ul>
                {data.warnings.map((warning) => (
                  <li key={warning}>{warning}</li>
                ))}
              </ul>
            </details>
          )}
        </div>
      </main>
      {profileModTarget && <ProfileModPicker profile={profileModTarget} mods={mods}
        busy={profileBusy} error={modActionError} onAssign={(mod) => addModToProfile(mod, profileModTarget)}
        onClose={() => { if (!profileWriteLock.current) setProfileModTargetId(null); }}
        onBrowse={() => {
          setProfileModTargetId(null);
          setSelectedGame(profileModTarget.gameId ?? "all");
          openView("mods");
        }} />}
      {modAction && <ModProfileActions kind={modAction.kind} mod={modAction.mod} profiles={profileState.profiles}
        busy={profileBusy} error={modActionError} onClose={() => { if (!profileWriteLock.current) setModAction(null); }}
        onAssign={(profile) => addModToProfile(modAction.mod, profile)}
        onRemove={() => void removeMod(modAction.mod)} />}
      {installationTarget && <ProfileInstallation root={installationTarget.root} profile={installationTarget.profile}
        onClose={() => setInstallationTarget(null)} />}
      {pendingLaunch && <ProfilePlay root={pendingLaunch.root} productId={pendingLaunch.product.id}
        gameId={pendingLaunch.gameId} profile={pendingLaunch.profile}
        gameName={gameLabels[pendingLaunch.gameId] ?? pendingLaunch.gameId}
        onClose={() => setPendingLaunch(null)} />}
    </div>
  );
}

function UpdateBanner({
  update,
  progress,
  busy,
  error,
  onInstall,
}: {
  update: ClientUpdateInfo;
  progress: DownloadProgress | null;
  busy: boolean;
  error: string | null;
  onInstall: () => void;
}) {
  const percent = progress ? downloadPercent(progress) : null;
  return (
    <section className="update-banner" role="alert" aria-live="polite">
      <div className="update-icon" aria-hidden="true">
        <DownloadCloud size={22} />
      </div>
      <div className="update-copy">
        <span>{t("ACTUALIZACIÓN DISPONIBLE")}</span>
        <strong>
          {PRODUCT_NAME} {update.version} {t("ya está listo")}
        </strong>
        <p>
          {error ??
            update.notes ??
            t("Versión instalada: {version}. Descarga firmada y verificada por Tauri.", { version: update.currentVersion })}
        </p>
        {busy && (
          <div className="update-progress" aria-label={t("Progreso de actualización")}>
            <span style={{ width: `${percent ?? 12}%` }} />
          </div>
        )}
      </div>
      <button type="button" disabled={busy} onClick={onInstall}>
        {busy ? (
          <RefreshCw className="spinning" size={16} />
        ) : (
          <DownloadCloud size={16} />
        )}
        {busy
          ? percent === null
            ? t("Descargando…")
            : t("Descargando {percent}%", { percent })
          : error
            ? t("Reintentar")
            : t("Actualizar ahora")}
      </button>
    </section>
  );
}

function ModRow({
  mod,
  selected,
  onSelect,
  busy,
  onAssign,
  onRemove,
}: {
  mod: ModSummary;
  selected: boolean;
  onSelect: () => void;
  busy: boolean;
  onAssign: () => void;
  onRemove: () => void;
}) {
  const { ref, visible } = useVisibleMod();
  const { data: presentation } = useModPresentation(mod, false, visible);
  return (
    <article className={"mod-row " + (selected ? "selected" : "")} onMouseEnter={onSelect} onFocusCapture={onSelect}
      data-search-target={searchTargetKey({ kind: "mod", modId: mod.id, version: mod.version })}>
      <button className="mod-select" type="button" onClick={onSelect}
        aria-label={t("Ver detalles de {name}", { name: mod.name })} aria-pressed={selected}>
      <ModArtwork source={presentation.icon} />
      <div className="mod-main">
        <div ref={ref}>
        <div className="mod-title">
          <strong>{mod.name}</strong>
          <span className="inspected-pill">
            <ShieldCheck size={12} />
            {t("Verificado")}
          </span>
        </div>
        <p>{mod.authors.join(", ")}</p>
        <ModGameBadges mod={mod} />
        <p className="mod-description-excerpt">{presentation.description || t("Ver descripción e imágenes")}</p>
        </div>
      </div>
      </button>
      <button
        className="assign-mod"
        type="button"
        onClick={onAssign}
        disabled={busy}
      >
        <Plus size={15} />
        {t("Añadir a perfiles")}
      </button>
      <button
        className="remove-mod"
        type="button"
        disabled={busy}
        onClick={onRemove}
        aria-label={t("Quitar ") + mod.name}
        title={t("Quitar de la biblioteca")}
      >
        <X size={16} />
      </button>
    </article>
  );
}

function ProfileCard({
  profile,
  packages,
  active,
  modsSupported,
  onAddMods,
  busy,
  launching,
  canPlay,
  onPlay,
  onActivate,
  onToggle,
  onToggleOption,
  onMove,
  onRename,
  onDelete,
  onRemoveMod,
}: {
  profile: ProfileSummary;
  packages: ModSummary[];
  active: boolean;
  modsSupported: boolean;
  onAddMods: () => void;
  busy: boolean;
  launching: boolean;
  canPlay: boolean;
  onPlay: () => void;
  onActivate: () => void;
  onToggle: (modId: string, enabled: boolean) => void;
  onToggleOption: (modId: string, optionId: string, enabled: boolean) => void;
  onMove: (modId: string, direction: ModMoveDirection) => void;
  onRename: (name: string) => void;
  onDelete: () => void;
  onRemoveMod: (modId: string) => void;
}) {
  const [editing, setEditing] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [draftName, setDraftName] = useState(profile.name);
  const enabledCount = profile.mods.filter((mod) => mod.enabled).length;
  const profileCard = useRef<HTMLElement>(null);
  const removingMod = useRef<string | null>(null);
  useEffect(() => {
    if (busy || !removingMod.current) return;
    const removed = !profile.mods.some((mod) => mod.id === removingMod.current);
    removingMod.current = null;
    if (removed && document.activeElement === document.body) {
      profileCard.current?.querySelector<HTMLButtonElement>("button:not([disabled])")?.focus();
    }
  }, [busy, profile.mods]);
  const movedButton = useRef<HTMLButtonElement | null>(null);
  useEffect(() => {
    if (busy || !movedButton.current) return;
    const button = movedButton.current;
    movedButton.current = null;
    if (!button.isConnected || (document.activeElement !== document.body && document.activeElement !== button)) return;
    // Native disabled buttons can lose focus during a save. Stay on the moved mod,
    // using an available control if it has just reached the first/last position.
    const target = button.disabled
      ? button.closest(".profile-mod-row")?.querySelector<HTMLButtonElement>("button:not([disabled])")
      : button;
    target?.focus({ preventScroll: true });
    target?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [busy, profile.mods]);
  function moveMod(button: HTMLButtonElement, modId: string, direction: ModMoveDirection) {
    movedButton.current = button;
    onMove(modId, direction);
  }
  return (
    <article ref={profileCard} className={"profile-card " + (active ? "active" : "")}
      data-search-target={searchTargetKey({ kind: "profile", profileId: profile.id, gameId: profile.gameId })}>
      <div className="profile-card-header">
        <div>
          <span>{profile.gameId ? gameLabels[profile.gameId] ?? profile.gameId : t("Perfil antiguo de colección · crea uno por juego")}</span>
          <h3>{profile.name}</h3>
        </div>
        <button
          className={active ? "active-profile-button" : "secondary-button"}
          type="button"
          disabled={busy || active || !profile.gameId}
          onClick={onActivate}
        >
          {active ? t("Activo") : t("Usar perfil")}
        </button>
      </div>
      <div className="profile-summary">
        <span>{profile.mods.length} mods</span>
        <span>{enabledCount} {t("activos")}</span>
        <span>{profile.edition}</span>
      </div>
      <div className="profile-management">
        {!editing && !confirmDelete && <>
          <button type="button" className="secondary-button"
            disabled={busy || !profile.gameId || !modsSupported}
            title={modsSupported ? t("Añadir mods") : t("La compatibilidad con mods para estos juegos llegará más adelante.")}
            onClick={onAddMods}><Plus size={15} />{modsSupported ? t("Añadir mods") : t("Mods próximamente")}</button>
          <button type="button" className="play-button" disabled={busy || !canPlay} onClick={onPlay}
            title={canPlay ? t("Jugar") : t("Configura y valida primero la instalación de esta colección")}>
            {launching ? <RefreshCw className="spinning" size={15} /> : <Play size={15} fill="currentColor" />}
            {t("Jugar")}
          </button>
          <button type="button" className="secondary-button" disabled={busy}
            onClick={() => { setDraftName(profile.name); setEditing(true); }}>
            <Pencil size={15} /> {t("Renombrar")}
          </button>
          <button type="button" className="secondary-button" disabled={busy}
            onClick={() => setConfirmDelete(true)}><Trash2 size={15} /> {t("Borrar perfil")}</button>
        </>}
        {editing && <form className="profile-edit" onSubmit={(event) => {
          event.preventDefault();
          if (!draftName.trim() || busy) return;
          onRename(draftName.trim()); setEditing(false);
        }}>
          <label>{t("Nombre del perfil")}
            <input autoFocus value={draftName} maxLength={256} disabled={busy}
              onChange={(event) => setDraftName(event.target.value)} />
          </label>
          <button type="submit" className="primary-button" disabled={busy || !draftName.trim()}>{t("Guardar")}</button>
          <button type="button" className="secondary-button" disabled={busy} onClick={() => setEditing(false)}>{t("Cancelar")}</button>
        </form>}
        {confirmDelete && <div className="profile-delete-confirm" role="group" aria-label={t("Confirmar borrado de perfil")}>
          <p>{t("Se borrará este perfil. Los mods importados y los archivos del juego se conservan.")}</p>
          <button type="button" className="danger-button" disabled={busy} onClick={() => { onDelete(); setConfirmDelete(false); }}>{t("Sí, borrar perfil")}</button>
          <button type="button" className="secondary-button" autoFocus disabled={busy} onClick={() => setConfirmDelete(false)}>{t("Cancelar")}</button>
        </div>}
      </div>
      {!modsSupported ? (
        <p className="profile-empty-copy">
          {t("Puedes usar perfiles distintos para cada ROM. La compatibilidad con mods llegará más adelante.")}
        </p>
      ) : profile.mods.length ? (
        <div className="profile-mod-list">
          <p className="profile-order-hint">{t("Arriba: mayor prioridad. Los nuevos mods se añaden al final.")}</p>
          {profile.mods.map((mod, index) => (
            <div className="profile-mod-entry" key={mod.id}>
            <div className="profile-mod-row">
              <div className="priority-controls" role="group" aria-label={t("Orden de prioridad de {name}", { name: mod.name })}>
                <button
                  type="button"
                  disabled={busy || !profile.gameId || index === 0}
                  onClick={(event) => moveMod(event.currentTarget, mod.id, "earlier")}
                  aria-label={t("Subir {name} una posición", { name: mod.name })}
                  title={t("Subir {name} una posición", { name: mod.name })}
                >
                  <ArrowUp size={14} />
                </button>
                <button
                  type="button"
                  disabled={busy || !profile.gameId || index === 0}
                  onClick={(event) => moveMod(event.currentTarget, mod.id, "first")}
                  aria-label={t("Llevar {name} al principio", { name: mod.name })}
                  title={t("Llevar {name} al principio", { name: mod.name })}
                >
                  <ChevronsUp size={16} />
                </button>
                <button
                  type="button"
                  disabled={busy || !profile.gameId || index === profile.mods.length - 1}
                  onClick={(event) => moveMod(event.currentTarget, mod.id, "later")}
                  aria-label={t("Bajar {name} una posición", { name: mod.name })}
                  title={t("Bajar {name} una posición", { name: mod.name })}
                >
                  <ArrowDown size={14} />
                </button>
                <button
                  type="button"
                  disabled={busy || !profile.gameId || index === profile.mods.length - 1}
                  onClick={(event) => moveMod(event.currentTarget, mod.id, "last")}
                  aria-label={t("Llevar {name} al final", { name: mod.name })}
                  title={t("Llevar {name} al final", { name: mod.name })}
                >
                  <ChevronsDown size={16} />
                </button>
              </div>
              <ModArtwork mod={packages.find((item) => item.id === mod.id && item.version === mod.version)} />
              <div>
                <strong>{mod.name}</strong>
                <span>
                  {t("Prioridad")} {index + 1} · {mod.version}
                </span>
              </div>
              <button
                className={"power-button " + (mod.enabled ? "enabled" : "")}
                type="button"
                disabled={busy || !profile.gameId}
                onClick={() => onToggle(mod.id, !mod.enabled)}
                aria-label={
                  (mod.enabled ? t("Desactivar ") : t("Activar ")) + mod.name
                }
              >
                <Power size={15} />
                {mod.enabled ? t("Activo") : t("Inactivo")}
              </button>
              <button type="button" className="profile-remove-mod" disabled={busy}
                title={t("Quitar del perfil")} aria-label={t("Quitar del perfil") + ": " + mod.name}
                onClick={() => { removingMod.current = mod.id; onRemoveMod(mod.id); }}><Trash2 size={15} /></button>
            </div>
            {(mod.options ?? []).length > 0 && (
              <details className="profile-mod-options">
                <summary>
                  {t("Componentes opcionales")} · {(mod.options ?? []).filter((option) => option.enabled).length}/{(mod.options ?? []).length}
                </summary>
                <div className="profile-mod-option-list">
                  {(mod.options ?? []).map((option) => (
                    <label key={option.id}>
                      <input
                        type="checkbox"
                        checked={option.enabled}
                        disabled={busy || !profile.gameId}
                        onChange={(event) => onToggleOption(mod.id, option.id, event.currentTarget.checked)}
                      />
                      <span>
                        <strong>{option.name}</strong>
                        <small>{t("{count} cambios", { count: option.operationCount })}</small>
                      </span>
                    </label>
                  ))}
                </div>
              </details>
            )}
            </div>
          ))}
        </div>
      ) : (
        <p className="profile-empty-copy">
          {t("Selecciona “Añadir” en un mod compatible.")}
        </p>
      )}
      <ProfilePlanDetails profile={profile} packages={packages} busy={busy} />
    </article>
  );
}

function ProfilePlanDetails({ profile, packages, busy }: {
  profile: ProfileSummary; packages: ModSummary[]; busy: boolean;
}) {
  const [open, setOpen] = useState(false);
  const [retry, setRetry] = useState(0);
  const [result, setResult] = useState<{
    key: string; report: ResolutionReport | null; preview: PatchPlanPreview | null; error: string | null;
  } | null>(null);
  const key = profilePreviewKey(profile, packages) + ":" + retry;
  const hasMods = profile.mods.some((mod) => mod.enabled);
  useEffect(() => {
    if (!open || busy || !profile.gameId || !hasMods) return;
    setResult(null);
    let cancelled = false;
    // Rapid ordering changes settle before expensive package verification begins.
    const timer = window.setTimeout(() => {
      void (async () => {
        try {
          const report = await resolveModProfile(profile.id);
          if (cancelled) return;
          if (report.profile !== profile.id) throw new Error("Profile mismatch");
          const preview = report.issues.length ? null : await previewProfilePlan(profile.id);
          if (!cancelled) setResult({ key, report, preview, error: null });
        } catch (reason) {
          if (!cancelled) setResult({ key, report: null, preview: null,
            error: reason instanceof Error ? reason.message : String(reason) });
        }
      })();
    }, 160);
    return () => { cancelled = true; clearTimeout(timer); };
  }, [open, busy, key, profile.id, profile.gameId, hasMods]);
  const current = result?.key === key ? result : null;
  return <details className="profile-plan-details" onToggle={(event) => setOpen(event.currentTarget.open)}>
    <summary>{t("Vista previa de cambios (avanzado)")}</summary>
    {open && <div>
      <p>{t("Cambios previstos para {profile}. Consultarlos es opcional; todavía no se aplican al juego.", { profile: profile.name })}</p>
      {!profile.gameId ? <p>{t("Perfil antiguo de colección · crea uno por juego")}</p>
        : !hasMods ? <p>{t("Este perfil no tiene mods activados.")}</p>
        : busy || !current ? <p role="status"><RefreshCw className="spinning" size={14} /> {t("Verificando paquetes…")}</p>
        : current.error ? <div role="alert">
          <p>{t("No se pudo calcular la vista previa.")}</p><p>{t(current.error)}</p>
          <button type="button" className="secondary-button" onClick={() => setRetry((value) => value + 1)}>{t("Reintentar")}</button>
        </div> : current.report?.issues.length ? <div role="alert">
          <strong>{t("Problemas de compatibilidad")}</strong>
          <ul>{current.report.issues.map((issue, index) => <li key={index}>{describeIssue(issue)}</li>)}</ul>
        </div> : current.preview ? <PlanPreviewPanel key={current.preview.previewId} preview={current.preview} onRefresh={() => setRetry((value) => value + 1)} /> : null}
    </div>}
  </details>;
}

function PlanPreviewPanel({ preview: initialPreview, onRefresh }: { preview: PatchPlanPreview; onRefresh: () => void }) {
  const titleId = useId();
  const [preview, setPreview] = useState(initialPreview);
  const [request, setRequest] = useState({ operations: 0, conflicts: 0 });
  const [loading, setLoading] = useState(false);
  const [pageError, setPageError] = useState(false);
  const operationList = useRef<HTMLDivElement>(null);
  const conflictList = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (request.operations === 0 && request.conflicts === 0 && preview === initialPreview) return;
    let cancelled = false;
    setLoading(true); setPageError(false);
    void readPreviewPage(initialPreview.previewId, request.operations, request.conflicts).then((page) => {
      if (cancelled) return;
      if (page.previewId !== initialPreview.previewId) throw new Error("Preview mismatch");
      setPreview(page);
    }).catch(() => { if (!cancelled) setPageError(true); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
    // Only a page selection starts a request; the returned page must not trigger another one.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialPreview.previewId, request.operations, request.conflicts]);
  useEffect(() => { operationList.current?.scrollTo({ top: 0 }); }, [preview.operationOffset]);
  useEffect(() => { conflictList.current?.scrollTo({ top: 0 }); }, [preview.conflictOffset]);
  return (
    <section className="plan-preview-panel" aria-labelledby={titleId} aria-busy={loading}>
      <div className="plan-preview-heading">
        <div>
          <h3 id={titleId}>{t("Cambios previstos")}</h3>
        </div>
        <div className="plan-metrics">
          <span>
            <strong>{preview.operationCount}</strong> {t("operaciones")}
          </span>
          <span>
            <strong>{formatBytes(preview.requiredStagingBytes)}</strong> staging
          </span>
          <span>
            <strong>{preview.verifiedPackages}</strong> {t("paquetes verificados")}
          </span>
        </div>
      </div>

      {!preview.installationBound && (
        <div className="plan-boundary-note">
          {t("Esta es una vista lógica y no instalable: aún no está vinculada a una instalación ni puede escribir en el juego.")}
        </div>
      )}

      {preview.conflictCount > 0 && (
        <div className="plan-conflicts">
          <strong>{preview.conflictCount} {t("colisiones requieren revisión")}</strong>
          <div ref={conflictList} id={`${titleId}-conflicts`} className="plan-conflict-list">
          {preview.conflicts.map((conflict) => (
            <div
              className="plan-conflict-row"
              key={`${conflict.target.kind}:${conflict.target.value}`}
              tabIndex={0}
            >
              <code>{conflict.target.value}</code>
              <span>{conflict.mods.join(" → ")}</span>
            </div>
          ))}
          </div>
          <PreviewPagination total={preview.conflictCount} offset={preview.conflictOffset} pageSize={preview.pageSize}
            busy={loading} controls={`${titleId}-conflicts`} onPage={(conflicts) => setRequest((current) => ({ ...current, conflicts }))} />
        </div>
      )}

      <div className="plan-operation-list" ref={operationList} id={`${titleId}-operations`}>
        {preview.operations.length ? (
          preview.operations.map((operation) => (
            <div className="plan-operation-row" key={operation.order} tabIndex={0}>
              <span className="plan-operation-order">
                {String(operation.order).padStart(3, "0")}
              </span>
              <span className={`plan-action action-${operation.action}`}>
                {actionLabel(operation.action)}
              </span>
              <div>
                <code>{operation.target.value}</code>
                <span>
                  {operation.sourceMod}
                  {operation.contentPath ? ` · ${operation.contentPath}` : ""}
                </span>
              </div>
              <span className="plan-operation-size">
                {operation.size === null ? "—" : formatBytes(operation.size)}
              </span>
            </div>
          ))
        ) : (
          <p className="plan-empty">{t("El perfil no contiene operaciones activas.")}</p>
        )}
      </div>
      <PreviewPagination total={preview.operationCount} offset={preview.operationOffset} pageSize={preview.pageSize}
        busy={loading} controls={`${titleId}-operations`} onPage={(operations) => setRequest((current) => ({ ...current, operations }))} />
      {loading && <p role="status">{t("Cargando página…")}</p>}
      {pageError && <div role="alert"><p>{t("No se pudo cargar la página. Actualiza la vista previa para continuar.")}</p>
        <button type="button" className="secondary-button" onClick={onRefresh}>{t("Actualizar vista previa")}</button></div>}
    </section>
  );
}

function actionLabel(action: PatchOperationPreview["action"]): string {
  if (action === "replace") return t("Reemplazar");
  if (action === "add") return t("Añadir");
  return t("Eliminar");
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KiB", "MiB", "GiB", "TiB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(value >= 10 ? 1 : 2)} ${units[unit]}`;
}

function describeIssue(issue: ResolutionIssue): string {
  switch (issue.kind) {
    case "missingDependency":
      return t("{source} necesita {dependency} {requirement}", { source: issue.source, dependency: issue.dependency, requirement: issue.requirement });
    case "disabledDependency":
      return t("{source} necesita que actives {dependency}", { source: issue.source, dependency: issue.dependency });
    case "incompatibleDependencyVersion":
      return t("{dependency} {actual} no cumple {requirement} para {source}", { dependency: issue.dependency, actual: issue.actual, requirement: issue.requirement, source: issue.source });
    case "declaredConflict":
      return t("{first} entra en conflicto con {second}", { first: issue.first, second: issue.second });
    case "dependencyCycle":
      return t("Ciclo de dependencias: {mods}", { mods: issue.mods.join(" → ") });
  }
}

function PakSourceSummary({ review }: { review: PakSourceReview }) {
  return <section className="repository-mod-summary" aria-label={t("PAK source summary")}>
    <div className="repository-mod-copy">
      <header>
        <FileArchive size={34} aria-hidden="true" />
        <div>
          <h3>{review.title}</h3>
          <p>{t("{count} PAK files · {size}", {
            count: review.files.length,
            size: formatBytes(review.files.reduce((total, file) => total + file.size, 0)),
          })}</p>
        </div>
      </header>
      <p>{t("All PAK files will be imported together as one mod. The game is not modified during import.")}</p>
      <details className="repository-files">
        <summary>{t("PAK files ({count})", { count: review.files.length })}</summary>
        <div className="repository-files-content">
          <ul>{review.files.map((file) => <li key={file.archivePath}>
            <code>{file.archivePath}</code> · {formatBytes(file.size)}
          </li>)}</ul>
        </div>
      </details>
    </div>
  </section>;
}

function RepositoryFiles({ review, luaChecks, onCheckLua, busy }: {
  review: RepositoryReview; luaChecks: LuaCheck[] | null; onCheckLua: () => void; busy: boolean;
}) {
  const [expanded, setExpanded] = useState(false);
  return (
    <details className="repository-files" onToggle={(event) => setExpanded(event.currentTarget.open)}>
      <summary>{t("Archivos que modifica ({count})", { count: review.files.length })}</summary>
      {expanded && <div className="repository-files-content">
        <p>{t("Rutas declaradas por el mod. Importar no modifica el juego.")}</p>
        {review.scripts.length > 0 && <>
          <p>{t("Incluye Lua. Importarlo no autoriza su ejecución.")}</p>
          <button type="button" className="secondary-button" disabled={busy} onClick={onCheckLua}>{t("Comprobar Lua")}</button>
          <p>{t("Comprueba la sintaxis sin ejecutar scripts. El puente con el juego aún no está disponible.")}</p>
          {luaChecks && <ul className="lua-check-results">{luaChecks.map((check) => <li key={check.target}>
            <code>{check.target}</code>: {check.valid ? t("Sintaxis válida") : check.error}
          </li>)}</ul>}
        </>}
        {review.warnings.map((warning) => <p className="source-game-warning" key={warning}>{t(warning)}</p>)}
        <ul>{review.files.map((path) => <li key={path}><code>{path}</code></li>)}</ul>
      </div>}
    </details>
  );
}

function GameFilter({
  products, extraGames = [], gameIds, selected, onChange, allowAll = true, disabled = false,
}: {
  products: ProductSlot[];
  extraGames?: string[];
  gameIds?: string[];
  selected: string;
  onChange: (gameId: string) => void;
  allowAll?: boolean;
  disabled?: boolean;
}) {
  return (
    <div className="game-filter" role="group" aria-label={t("Filtrar por juego")}>
      {allowAll && <button type="button" disabled={disabled} aria-pressed={selected === "all"} onClick={() => onChange("all")}>
        {t("Todos los juegos")}
      </button>}
      {products.flatMap((product) => product.games
        .filter((gameId) => !gameIds || gameIds.includes(gameId))
        .map((gameId) => (
        <button
          type="button"
          key={gameId}
          disabled={disabled}
          aria-pressed={selected === gameId}
          title={gameLabels[gameId] ?? gameId}
          aria-label={gameLabels[gameId] ?? gameId}
          onClick={() => onChange(gameId)}
        >
          {shortGameLabels[gameId] ?? gameId}
        </button>
      )))}
      {extraGames.filter((gameId) => !gameIds || gameIds.includes(gameId)).map((gameId) => (
        <button type="button" key={gameId} disabled={disabled}
          aria-pressed={selected === gameId} title={gameLabels[gameId] ?? gameId}
          aria-label={gameLabels[gameId] ?? gameId} onClick={() => onChange(gameId)}>
          {shortGameLabels[gameId] ?? gameId}
        </button>
      ))}
    </div>
  );
}

function shortProductName(productId: string) {
  if (productId === "kh-1.5-2.5") return "KH 1.5+2.5";
  if (productId === "kh-2.8") return "KH 2.8";
  if (productId === "kh3") return "KH3";
  return "Kingdom Hearts";
}

interface ProductCardProps {
  product: ProductSlot;
  index: number;
  busy: boolean;
  onSelect: () => void;
  onManage: () => void;
}

function ProductCard({
  product,
  index,
  busy,
  onSelect,
  onManage,
}: ProductCardProps) {
  const isInstalled = product.installations.length > 0;
  const isValidated = product.installations.some(
    (installation) => installation.validation.state === "validated",
  );
  return (
    <article className={"product-card product-" + (index + 1)}>
      <div className="game-art">
        <span className="art-number">{collectionMark(product.id)}</span>
        <div className="art-symbol" aria-hidden="true">
          {product.id === "kh3" ? <Layers3 /> : <Gamepad2 />}
        </div>
        <div className="art-glow" />
      </div>

      <div className="card-body">
        <div className="card-title-row">
          <div>
            <span className="collection-label">{t("Colección PC")}</span>
            <h3>{product.displayName}</h3>
          </div>
          <span
            className={
              "state-pill " +
              (isValidated ? "valid" : isInstalled ? "warning" : "empty")
            }
          >
            {isValidated
              ? t("Validada")
              : isInstalled
                ? t("Revisar")
                : t("No encontrada")}
          </span>
        </div>

        <div className="games-list">
          {product.games.map((game) => (
            <span key={game}>{gameLabels[game] ?? game}</span>
          ))}
        </div>

        <div className="installations">
          {product.installations.length ? (
            product.installations.map((installation) => (
              <InstallationRow
                installation={installation}
                key={installation.store + "-" + installation.root}
              />
            ))
          ) : (
            <div className="empty-installation">
              <HardDrive size={20} />
              <div>
                <strong>{t("No detectado")}</strong>
                <span>{t("Busca automáticamente o elige su carpeta.")}</span>
              </div>
            </div>
          )}
        </div>

        <div className="card-actions">
          <button
            className="secondary-button select-button"
            type="button"
            onClick={onSelect}
            disabled={busy}
          >
            {busy ? (
              <RefreshCw className="spinning" size={16} />
            ) : (
              <FolderOpen size={16} />
            )}
            {t("Elegir carpeta")}
          </button>
          <button
            className="manage-button"
            type="button"
            onClick={onManage}
          >
            {t("Ver juegos")}
            <ChevronRight size={16} />
          </button>
        </div>
      </div>
    </article>
  );
}

function preferredInstallation(
  product: ProductSlot,
): InstallationCandidate | null {
  const validated = product.installations.filter(
    (installation) => installation.validation.state === "validated",
  );
  return (
    validated.find(
      (installation) => installation.store.toLowerCase() === "steam",
    ) ??
    validated[0] ??
    null
  );
}

function InstallationRow({
  installation,
}: {
  installation: InstallationCandidate;
}) {
  const valid = installation.validation.state === "validated";
  return (
    <div
      className={
        "installation-row " + (valid ? "validated" : "needs-review")
      }
    >
      <div className="store-icon">
        {installation.store === "Manual" ? (
          <FolderOpen size={17} />
        ) : (
          <Gamepad2 size={17} />
        )}
      </div>
      <div className="installation-copy">
        <div>
          <strong>{installation.store}</strong>
          <span>{installation.version}</span>
        </div>
        <p title={installation.root}>{installation.root}</p>
        {!valid && installation.validation.issues[0] && (
          <small>{installation.validation.issues[0]}</small>
        )}
      </div>
      <div
        className={"validation-icon " + (valid ? "valid" : "warning")}
      >
        {valid ? <ShieldCheck size={18} /> : <CircleAlert size={18} />}
      </div>
    </div>
  );
}

function collectionMark(productId: ProductSlot["id"]): string {
  if (productId === "kh-1.5-2.5") return "1.5+2.5";
  if (productId === "kh-2.8") return "2.8";
  return "III";
}

export default App;
