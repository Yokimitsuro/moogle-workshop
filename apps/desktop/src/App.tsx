import { availableLocales, localeNames, t, useLocale } from "./i18n";
import { transferSize } from "./transferSize";
import {
  ArrowDown,
  ArrowUp,
  Compass,
  ChevronsUp,
  ChevronsDown,
  Boxes,
  Check,
  CheckCircle2,
  ChevronRight,
  CircleAlert,
  FileArchive,
  FolderOpen,
  Gamepad2,
  Globe2,
  HardDrive,
  LibraryBig,
  Link2,
  PackagePlus,
  Palette,
  Pencil,
  Trash2,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Settings2,
  ShieldCheck,
  SlidersHorizontal,
  TriangleAlert,
  DownloadCloud,
  X,
} from "lucide-react";
import { PRODUCT_NAME } from "./branding";
import { ModArtwork, ModDetailPanel, ModGameBadges, useModPresentation, useVisibleMod } from "./ModPresentation";
import { gameLabels, shortGameLabels } from "./gameLabels";
import { loadArtwork } from "./themeArt";
import { gameStyle, themeIds, themes, themeStyle, useTheme } from "./themes";
import { GlobalSearch } from "./GlobalSearch";
import { searchTargetKey, type SearchTarget } from "./localSearch";
import { profilePreviewKey } from "./profilePreviewKey";
import { actionLabel } from "./planActions";
import { loadManualRoots, restoreManualInstallations, saveManualRoot, withManualInstallation } from "./manualInstallations";
import { PreviewPagination } from "./PreviewPagination";
import { ImportProgressPanel, isImportCancelled, useImportOperation } from "./importOperation";
import { needsDecision, sourceImportState } from "./sourceImportState";
import { RepositoryModSummary } from "./RepositoryModSummary";
import moogleLogo from "./assets/logo-mw.png";
import { libraryGames, parseActiveView, type ActiveView, type LibraryCollection } from "./navigation";
import { compatibleVariant, modsForGame, profilesUsingRelease } from "./gameScope";
import { ModProfileActions, ProfileModPicker } from "./ModProfileActions";
import { chosenGameProfile, gameProfileStorageKey, profilesForGame, readGameProfileChoices, seedGameProfileChoices, type GameProfileChoices } from "./gameProfiles";
import { GameProfilePicker } from "./ProfileLaunch";
import { ProfilePlay } from "./ProfilePlay";
import { ProfileInstallation } from "./ProfileInstallation";
import { ApprovedCode } from "./ApprovedCode";
import { ModCatalog } from "./ModCatalog";
import { defaultCatalogFilters } from "./catalogFilters";
import { KhMelonMixLibraryGames, KhMelonMixPanel } from "./KhMelonMixPanel";
import {
  availableKhMelonMixGames,
  isKhMelonMixGame,
  khMelonMixLaunchId,
  khMelonMixProduct,
} from "./khMelonMixGames";
import type { ModMoveDirection } from "./modOrder";
import { explainError } from "./nativeErrors";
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
} from "./api";
import type {
  DiscoveryResponse,
  ExternalDownloadResponse,
  RepositoryReview,
  PakSourceReview,
  InstallationCandidate,
  ModSummary,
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

function initialView(): ActiveView {
  return parseActiveView(
    new URLSearchParams(window.location.search).get("preview-view"),
  );
}

function App() {
  const importOperation = useImportOperation();
  const { locale, setPreference } = useLocale();
  const { theme, setTheme } = useTheme();
  const [activeView, setActiveView] = useState<ActiveView>(initialView);
  const [catalogFilters, setCatalogFilters] = useState(defaultCatalogFilters);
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
  const [choosingProfileGame, setChoosingProfileGame] = useState(false);
  const [importing, setImporting] = useState(false);
  const [sourceUrl, setSourceUrl] = useState("");
  const [sourceReview, setSourceReview] =
    useState<ExternalSourceReview | null>(null);
  const [sourceError, setSourceError] = useState<string | null>(null);
  const [riskAccepted, setRiskAccepted] = useState(false);
  const [sourceDownloading, setSourceDownloading] = useState(false);
  const [importedMod, setImportedMod] =
    useState<{ mod: ModSummary; profile: ProfileSummary | null } | null>(null);
  const [sourceDownload, setSourceDownload] =
    useState<ExternalDownloadResponse | null>(null);
  const [repositoryReview, setRepositoryReview] = useState<RepositoryReview | null>(null);
  const [localPakReview, setLocalPakReview] = useState<PakSourceReview | null>(null);
  const [sourceLocalPath, setSourceLocalPath] = useState<string | null>(null);
  const [sourceGame, setSourceGame] = useState("");
  const sourceImported = sourceDownload?.state === "imported";
  const sourceImport = sourceImportState({
    kind: sourceReview?.kind ?? null, review: repositoryReview, game: sourceGame,
    riskAccepted, downloading: sourceDownloading, operationActive: !!importOperation.progress,
    imported: sourceImported,
  });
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
      setData(await restoreManualInstallations(
        await discoverInstallations(), loadManualRoots(), validateManualInstallation));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setLoading(false);
    }
  }, []);

  // Stored pictures first; missing ones are looked for once the games are known.
  useEffect(() => { void loadArtwork(null); }, []);
  useEffect(() => {
    if (data) void loadArtwork(data.products.flatMap((product) => product.installations.map(({ root }) => root)));
  }, [data]);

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
    setChoosingProfileGame(false);
    requestAnimationFrame(() => {
      document.querySelector<HTMLElement>(".content")?.scrollTo({ top: 0 });
      document.querySelector<HTMLElement>(".page-view")?.focus({ preventScroll: true });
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
    setSourceError(null);
    setSourceReview(null);
    setRiskAccepted(false);
    setSourceDownload(null);
    setImportedMod(null);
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

  function addFromCatalog(repository: string) {
    reviewExternalSource("https://github.com/" + repository);
    openView("source");
  }

  async function downloadReviewedSource() {
    if (!sourceReview || sourceImport.disabled) return;
    setSourceDownloading(true);
    setSourceError(null);
    setSourceDownload(null);
    try {
      let review = repositoryReview;
      let game = sourceGame;
      if ((sourceReview.kind === "git-repository" || isLegacyArchiveKind(sourceReview.kind)) && !review) {
        const reviewed = await importOperation.run((operation) => sourceReview.kind === "git-repository"
          ? inspectRepositorySource(sourceReview.normalizedUrl, riskAccepted, operation)
          : inspectLegacyArchiveUrlSource(sourceReview.normalizedUrl, riskAccepted, operation));
        review = reviewed;
        game = reviewed.detectedGame ?? "";
        setRepositoryReview(reviewed);
        setSourceGame(game);
        // The player already accepted adding it, so nothing else is asked without a reason.
        if (needsDecision(reviewed)) return;
      }
      const downloaded = await importOperation.run((operation) => review
        ? importReviewedRepository(review.token, game || null, riskAccepted, operation)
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

  async function selectManualRoot(product: ProductSlot) {
    setBusyProduct(product.id);
    setError(null);
    try {
      const root = await chooseInstallationRoot();
      if (!root) {
        return;
      }
      const result = await validateManualInstallation(product.id, root);
      // A wrong folder is shown with its problem but never replaces a remembered one.
      if (result.validation.state === "validated") saveManualRoot(product.id, result.root);
      setData((current) => current && withManualInstallation(current, product.id, result));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusyProduct(null);
    }
  }

  function forgetManualRoot(product: ProductSlot) {
    saveManualRoot(product.id, null);
    setData((current) => current && withManualInstallation(current, product.id, null));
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
      setImportedMod({ mod: summary, profile: prepared ?? null });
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
    setImportedMod(null);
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
              ? "Varios archivos PAK del ordenador"
              : "Archivo PAK del ordenador",
            readiness: "ready",
          });
          setLocalPakReview(pakReview);
          setRepositoryReview(null);
          setSourceGame("");
          setRiskAccepted(false);
          setSourceDownload(null);
          setSourceError(null);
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
            ? "Archivo ZIP del ordenador"
            : "Archivo de KHPCPatchManager",
          readiness: "translator-required",
        });
        setRepositoryReview(reviewed);
        setLocalPakReview(null);
        setSourceGame(reviewed.detectedGame ?? "");
        setRiskAccepted(false);
        setSourceDownload(null);
        setSourceError(null);
        openView("source");
        return;
      }
      const summary = await importOperation.run((operation) => importModPackage(path, operation));
      // This file needs no review, so nothing from an earlier link should stay on screen.
      setSourceUrl("");
      setSourceReview(null);
      setSourceDownload(null);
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

  function createProfile(gameId: string) {
    const product = profileProducts.find((item) => item.games.includes(gameId));
    if (!product) return;
    setChoosingProfileGame(false);
    setSelectedGame(gameId);
    void changeProfiles(async () => {
      const state = await createModProfile(product.id, gameId, gameLabels[gameId] ?? gameId);
      if (state.activeProfile) rememberGameProfile(gameId, state.activeProfile);
      return state;
    });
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
            <span>{t("Gestor de mods KH")}</span>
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
          <button
            className={"nav-item " + (activeView === "catalog" ? "active" : "")}
            aria-current={activeView === "catalog" ? "page" : undefined}
            type="button"
            onClick={() => openView("catalog")}
          >
            <Compass size={18} />
            {t("Catálogo")}
          </button>
          <button
            className={"nav-item " + (activeView === "source" ? "active" : "")}
            aria-current={activeView === "source" ? "page" : undefined}
            type="button"
            onClick={() => openView("source")}
          >
            <PackagePlus size={18} />
            {t("Añadir mods")}
          </button>
        </nav>

        <div className="sidebar-footer">
          <button
            className={"nav-item " + (activeView === "settings" ? "active" : "")}
            aria-current={activeView === "settings" ? "page" : undefined}
            type="button"
            onClick={() => openView("settings")}
          >
            <Settings2 size={18} />
            {t("Ajustes")}
          </button>
        </div>
      </aside>

      <main className="workspace">
        <header className="topbar">
          <GlobalSearch products={data?.products ?? []} mods={mods} profiles={profileState.profiles} onNavigate={navigateSearch} />
          <div className="topbar-actions">
            <span aria-live="polite">
              {controllerConnected && <span className="controller-badge">
                <Gamepad2 size={16} />
                {t("Mando conectado")}
              </span>}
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

        <div className="content">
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
          {error && (
            <div className="error-banner" role="alert">
              <CircleAlert size={19} />
              <span>{explainError(error)}</span>
              <button type="button" onClick={() => setError(null)}>
                {t("Cerrar")}
              </button>
            </div>
          )}
          {activeView === "library" && (
            <>
          <section className="library-section" aria-label={t("Juegos individuales")}>
            <div className="section-heading library-heading">
              <div>
                <h1>{t("Biblioteca")}</h1>
                <p>{t("Elige un juego y un perfil, y pulsa Jugar.")}</p>
              </div>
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
              {libraryGames(data?.products ?? [], libraryCollection).map(({ product, gameId }) => {
                const installation = preferredInstallation(product);
                const gameProfiles = profilesForGame(profileState.profiles, product, gameId);
                const launchProfile = profileForGame(product, gameId);
                return (
                  <article className="library-game" style={gameStyle(gameId)} key={gameId}
                    data-search-target={searchTargetKey({ kind: "game", gameId, productId: product.id })}>
                    <div className="library-game-mark">
                      <span>{shortGameLabels[gameId] ?? gameId}</span>
                    </div>
                    <div className="library-game-copy">
                      <strong>{gameLabels[gameId] ?? gameId}</strong>
                      <small className={installation ? undefined : "missing"}>
                        {installation
                          ? t("Listo para jugar") + " · " + installation.store
                          : t("Falta indicar dónde está instalado")}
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

            </>
          )}

          {activeView === "catalog" && <ModCatalog
            library={mods}
            busy={sourceDownloading || !!importOperation.progress}
            filters={catalogFilters}
            onFilters={setCatalogFilters}
            onAdd={addFromCatalog}
          />}

          {activeView === "source" && (
          <section id="browse">
            <div className="section-heading">
              <div>
                <h1>{t("Añadir mods")}</h1>
                <p>{t("Pega el enlace de un mod o elige un archivo que ya tengas en el ordenador.")}</p>
              </div>
            </div>

            <div className="source-review" id="source-review">
              <form className="source-input-row" onSubmit={(event) => {
                event.preventDefault();
                if (!sourceUrl.trim() || sourceDownloading || importOperation.progress) return;
                reviewExternalSource();
              }}>
                <label>
                  <Link2 size={18} aria-hidden="true" />
                  <span className="sr-only">{t("Enlace del mod")}</span>
                  <input
                    value={sourceUrl}
                    disabled={sourceDownloading || !!importOperation.progress}
                    spellCheck={false}
                    onChange={(event) => {
                      setSourceUrl(event.target.value);
                      setSourceReview(null);
                      setRiskAccepted(false);
                      setSourceDownload(null);
                      setRepositoryReview(null);
                      setLocalPakReview(null);
                      setSourceLocalPath(null);
                      setSourceGame("");
                      setSourceError(null);
                    }}
                    placeholder={t("https://… o Autor/Repositorio")}
                  />
                </label>
                <button
                  type="submit"
                  className="primary-button"
                  disabled={!sourceUrl.trim() || sourceDownloading || !!importOperation.progress}
                >
                  {t("Continuar")}
                </button>
              </form>
              <p className="source-hint">
                {t("Funciona con GitHub y otros repositorios Git, y con archivos .khmod, .pak y de KHPCPatchManager.")}
              </p>
              {sourceError && (
                <span className="source-error" role="alert">
                  {explainError(sourceError)}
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
                          ? t("Mod leído")
                          : t("Pendiente de leer")
                        : t("Todavía no compatible")}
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
                          <RepositoryFiles key={repositoryReview.token} review={repositoryReview} />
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
                  {!repositoryReview && !sourceImported && <p className="compatibility-gate">
                    {!riskAccepted
                      ? t("Marca la casilla de arriba para poder continuar.")
                      : t("Se descargará, se comprobará y se añadirá a tu biblioteca.")}
                  </p>}
                    {!sourceImported && <div className="source-actions">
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
                          : sourceDownloading
                            ? t("Añadiendo…")
                            : repositoryReview || localPakReview ? t("Añadir") : t("Descargar y añadir")}
                      </button>
                    </div>}
                  {sourceDownload && (
                    <div className="quarantine-result" role="status">
                      <ShieldCheck size={18} />
                      <div>
                        <strong>
                          {sourceDownload.state === "imported"
                            ? t("Mod añadido a tu biblioteca")
                            : t("Archivo guardado, sin instalar")}
                        </strong>
                        {sourceDownload.importedMod && (
                          <span>
                            {t("Juegos:")} {[...new Set(sourceDownload.importedMod.variants.flatMap((variant) => variant.games))]
                              .map((game) => gameLabels[game] ?? game).join(", ")}
                          </span>
                        )}
                        <ImportedProfile imported={importedMod} />
                        {sourceDownload.importedDependencies.length > 0 && <span>
                          {t("{count} dependencias importadas junto con este mod.", {
                            count: sourceDownload.importedDependencies.length,
                          })}
                        </span>}
                        <details>
                          <summary>{t("Detalles técnicos")}</summary>
                          <p>{formatBytes(sourceDownload.size)} · SHA-256 {sourceDownload.sha256.slice(0, 12)}…</p>
                          <p>{sourceDownload.path}</p>
                        </details>
                      </div>
                      {sourceDownload.state === "imported" && <button type="button" className="secondary-button"
                        onClick={() => openView("mods")}>
                        <Boxes size={16} />
                        {t("Ver en Mis mods")}
                      </button>}
                    </div>
                  )}
                </div>
              )}
              <div className="source-file">
                <span>{t("¿Ya lo tienes descargado?")}</span>
                <button
                  className="secondary-button"
                  type="button"
                  onClick={() => void importMod()}
                  disabled={importing || !!importOperation.progress}
                >
                  {importing ? <RefreshCw className="spinning" size={16} /> : <FolderOpen size={16} />}
                  {t("Elegir archivo")}
                </button>
              </div>
              {importedMod && !sourceDownload && (
                <div className="quarantine-result" role="status">
                  <ShieldCheck size={18} />
                  <div>
                    <strong>{t("Mod añadido a tu biblioteca")}</strong>
                    <span>{importedMod.mod.name}</span>
                    <ImportedProfile imported={importedMod} />
                  </div>
                  <button type="button" className="secondary-button" onClick={() => openView("mods")}>
                    <Boxes size={16} />
                    {t("Ver en Mis mods")}
                  </button>
                </div>
              )}
            </div>

            <p className="external-warning" role="note">
              <TriangleAlert size={18} aria-hidden="true" />
              {t("Estos mods los crea la comunidad y Moogle Workshop no los revisa. Añade solo los que te den confianza.")}
            </p>
          </section>
          )}

          {activeView === "settings" && (
          <>
          <div className="section-heading">
            <h1>{t("Ajustes")}</h1>
          </div>
          <section className="preferences-panel" aria-labelledby="theme-title">
            <h2 id="theme-title"><Palette size={20} /> {t("Tema")}</h2>
            <p>{t("Cambia los colores y el fondo de la aplicación. Hay uno por cada Kingdom Hearts.")}</p>
            <div className="theme-grid" role="group" aria-labelledby="theme-title">
              {themeIds.map((choice) => (
                <button key={choice} type="button" className="theme-choice" style={themeStyle(choice)}
                  aria-pressed={theme === choice} onClick={() => setTheme(choice)}>
                  {themes[choice].name}
                  {theme === choice && <Check aria-hidden="true" />}
                </button>
              ))}
            </div>
          </section>
          <section className="preferences-panel" aria-label={t("Idioma de la aplicación")}>
            <div>
              <h2><Globe2 size={20} /> {t("Idioma")}</h2>
              <p>{t("Se detecta automáticamente. Puedes cambiarlo aquí.")}</p>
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
          <ApprovedCode />
          <div className="section-heading settings-heading">
            <div>
              <h2>{t("Tus juegos")}</h2>
              <p>{t("Los de Steam y Epic se encuentran solos. Si falta alguno, elige su carpeta.")}</p>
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

          <section className="product-grid" aria-busy={loading}>
            {loading && !data
              ? Array.from({ length: 3 }, (_, index) => (
                  <div className="product-card skeleton-card" key={index}>
                    <div className="skeleton art-skeleton" />
                    <div className="skeleton line wide" />
                    <div className="skeleton line" />
                    <div className="skeleton panel-skeleton" />
                  </div>
                ))
              : data?.products.map((product) => (
                  <ProductCard
                    key={product.id}
                    product={product}
                    busy={busyProduct === product.id}
                    onSelect={() => void selectManualRoot(product)}
                    onForget={() => forgetManualRoot(product)}
                    onRestore={(root) => setInstallationTarget({ root, profile: null })}
                    onManage={() => openLibrary(product.id)}
                  />
                ))}
          </section>
          <KhMelonMixPanel root={khCollectionRoot} onStatusChange={setKhMelonMixStatus} />
          </>
          )}

          {activeView === "mods" && (
          <section id="mods">
            <div className="section-heading">
              <div>
                <h1>{t("Mis mods")}</h1>
                <p>{t("Añade un mod a un perfil para usarlo al jugar.")}</p>
              </div>
              <button className="primary-button" type="button" onClick={() => openView("source")}>
                <PackagePlus size={16} />
                {t("Añadir mods")}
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
              <div className="empty-state">
                <FileArchive size={34} aria-hidden="true" />
                <strong>{isKhMelonMixGame(selectedGame)
                  ? t("La compatibilidad con mods para estos juegos llegará más adelante.")
                  : selectedGame === "all" ? t("Aún no tienes mods") : t("No tienes mods para este juego")}</strong>
                <p>
                  {isKhMelonMixGame(selectedGame)
                    ? t("Puedes crear y elegir perfiles ahora; la instalación de mods se añadirá en una versión futura.")
                    : t("Busca uno en el catálogo, pega su enlace o elige un archivo que ya tengas en el ordenador.")}
                </p>
                {!isKhMelonMixGame(selectedGame) && <div className="heading-actions">
                  <button className="secondary-button" type="button" onClick={() => openView("catalog")}>
                    <Compass size={16} />
                    {t("Ver el catálogo")}
                  </button>
                  <button className="primary-button" type="button" onClick={() => openView("source")}>
                    <PackagePlus size={16} />
                    {t("Añadir mods")}
                  </button>
                </div>}
              </div>
            )}
          </section>
          )}

          {activeView === "profiles" && (
          <section id="profiles">
            <div className="section-heading">
              <div>
                <h1>{t("Perfiles")}</h1>
                <p>{t("Un perfil guarda qué mods usas en un juego. Puedes tener varios y elegir uno antes de jugar.")}</p>
              </div>
              <button
                className="primary-button"
                type="button"
                aria-expanded={selectedProduct ? undefined : choosingProfileGame}
                disabled={profileBusy || launchingGame !== null || pendingLaunch !== null || !profileProducts.length}
                onClick={() => selectedProduct ? createProfile(selectedGame) : setChoosingProfileGame((value) => !value)}
              >
                <Plus size={16} />
                {t("Crear perfil")}
              </button>
            </div>

            {choosingProfileGame && !selectedProduct && <div className="profile-game-choice">
              <strong>{t("¿Para qué juego es el perfil?")}</strong>
              <GameFilter products={data?.products ?? []} extraGames={khMelonMixGames} selected=""
                onChange={createProfile} allowAll={false} disabled={profileBusy} />
            </div>}

            {(!choosingProfileGame || selectedProduct) && <GameFilter products={data?.products ?? []} extraGames={khMelonMixGames}
              selected={selectedGame} onChange={setSelectedGame} />}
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
              <div className="empty-state">
                <SlidersHorizontal size={34} aria-hidden="true" />
                <strong>{selectedGame === "all" ? t("Crea tu primer perfil") : t("No hay perfiles para este juego")}</strong>
                <p>{t("Pulsa Crear perfil y después añádele los mods que quieras usar.")}</p>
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
          ? progress?.downloaded
            ? transferSize(progress.downloaded, progress.total)
            : t("Descargando…")
          : error
            ? t("Reintentar")
            : t("Actualizar ahora")}
      </button>
    </section>
  );
}

/** Says which profile the import used, so the player knows the mod is ready. */
function ImportedProfile({ imported }: { imported: { mod: ModSummary; profile: ProfileSummary | null } | null }) {
  const profile = imported?.profile;
  const selection = profile?.mods.find((mod) => mod.id === imported?.mod.id);
  if (!profile || !selection) return null;
  return <span>{selection.enabled
    ? t("Activado en «{profile}».", { profile: profile.name })
    : t("Está en «{profile}», desactivado.", { profile: profile.name })}</span>;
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
        <strong className="mod-title">{mod.name}</strong>
        <p>{mod.authors.join(", ")}</p>
        <ModGameBadges mod={mod} />
        <p className="mod-description-excerpt">{presentation.description}</p>
        </div>
      </div>
      </button>
      <button
        className="secondary-button"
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
    <article ref={profileCard} className={"profile-card " + (active ? "active" : "")} style={gameStyle(profile.gameId ?? "")}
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
          {active ? t("En uso") : t("Usar perfil")}
        </button>
      </div>
      {profile.mods.length > 0 && <p className="profile-summary">{t("{enabled} de {total} mods activados", { enabled: enabledCount, total: profile.mods.length })}</p>}
      <div className="profile-management">
        {!editing && !confirmDelete && <>
          <button type="button" className="play-button" disabled={busy || !canPlay} onClick={onPlay}
            title={canPlay ? t("Jugar") : t("Configura y valida primero la instalación de esta colección")}>
            {launching ? <RefreshCw className="spinning" size={15} /> : <Play size={15} fill="currentColor" />}
            {t("Jugar")}
          </button>
          <button type="button" className="secondary-button"
            disabled={busy || !profile.gameId || !modsSupported}
            title={modsSupported ? t("Añadir mods") : t("La compatibilidad con mods para estos juegos llegará más adelante.")}
            onClick={onAddMods}><Plus size={15} />{modsSupported ? t("Añadir mods") : t("Mods próximamente")}</button>
          <span className="profile-tools">
            <button type="button" className="icon-button" disabled={busy}
              aria-label={t("Renombrar") + ": " + profile.name} title={t("Renombrar")}
              onClick={() => { setDraftName(profile.name); setEditing(true); }}><Pencil size={16} /></button>
            <button type="button" className="icon-button" disabled={busy}
              aria-label={t("Borrar perfil") + ": " + profile.name} title={t("Borrar perfil")}
              onClick={() => setConfirmDelete(true)}><Trash2 size={16} /></button>
          </span>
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
          <p className="profile-order-hint">{t("Si dos mods cambian lo mismo, gana el que esté más arriba.")}</p>
          {profile.mods.map((mod, index) => (
            <div className={"profile-mod-entry " + (mod.enabled ? "" : "off")} key={mod.id}>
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
              <div className="profile-mod-copy">
                <strong title={mod.name}>{mod.name}</strong>
                {!isGitVersion(mod.version) && <span>{t("Versión")} {mod.version}</span>}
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
                <i aria-hidden="true" />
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
          {t("Todavía no tiene mods. Pulsa Añadir mods para elegirlos.")}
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
            <strong>{formatBytes(preview.requiredStagingBytes)}</strong> {t("de espacio temporal")}
          </span>
          <span>
            <strong>{preview.verifiedPackages}</strong> {t("paquetes verificados")}
          </span>
        </div>
      </div>

      {!preview.installationBound && (
        <div className="plan-boundary-note">
          {t("Esto es solo una vista previa. No cambia nada en el juego.")}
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

/** Mods read from Git carry a generated version that means nothing to people. */
function isGitVersion(version: string): boolean {
  return version.startsWith("0.0.0+git.");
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
  return <section className="repository-mod-summary" aria-label={t("Resumen del archivo PAK")}>
    <div className="repository-mod-copy">
      <header>
        <FileArchive size={34} aria-hidden="true" />
        <div>
          <h3>{review.title}</h3>
          <p>{t("{count} archivos PAK · {size}", {
            count: review.files.length,
            size: formatBytes(review.files.reduce((total, file) => total + file.size, 0)),
          })}</p>
        </div>
      </header>
      <p>{t("Todos los archivos PAK se añadirán juntos como un solo mod. Añadirlo no modifica el juego.")}</p>
      <details className="repository-files">
        <summary>{t("Archivos PAK ({count})", { count: review.files.length })}</summary>
        <div className="repository-files-content">
          <ul>{review.files.map((file) => <li key={file.archivePath}>
            <code>{file.archivePath}</code> · {formatBytes(file.size)}
          </li>)}</ul>
        </div>
      </details>
    </div>
  </section>;
}

function RepositoryFiles({ review }: { review: RepositoryReview }) {
  const [expanded, setExpanded] = useState(false);
  return (
    <details className="repository-files" onToggle={(event) => setExpanded(event.currentTarget.open)}>
      <summary>{t("Archivos que modifica ({count})", { count: review.files.length })}</summary>
      {expanded && <div className="repository-files-content">
        <p>{t("Añadirlo a tu biblioteca no modifica el juego.")}</p>
        {review.scripts.length > 0 && <p>{t("Ejecuta código en el juego. Se te pedirá permiso antes de usarlo.")}</p>}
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
  busy: boolean;
  onSelect: () => void;
  onForget: () => void;
  onRestore: (root: string) => void;
  onManage: () => void;
}

function ProductCard({
  product,
  busy,
  onSelect,
  onForget,
  onRestore,
  onManage,
}: ProductCardProps) {
  const installed = preferredInstallation(product);
  const isInstalled = product.installations.length > 0;
  const isValidated = product.installations.some(
    (installation) => installation.validation.state === "validated",
  );
  return (
    <article className="product-card" style={gameStyle(product.games[0] ?? "")}>
      <div className="game-art">
        <span className="art-number" aria-hidden="true">{collectionMark(product.id)}</span>
      </div>

      <div className="card-body">
        <div className="card-title-row">
          <h3>{product.displayName}</h3>
          <span
            className={
              "state-pill " +
              (isValidated ? "valid" : isInstalled ? "warning" : "empty")
            }
          >
            {isValidated
              ? t("Encontrado")
              : isInstalled
                ? t("Revisar")
                : t("No encontrado")}
          </span>
        </div>

        <p className="games-list">{product.games.map((game) => gameLabels[game] ?? game).join(" · ")}</p>

        <div className="installations">
          {product.installations.length ? (
            product.installations.map((installation) => (
              <InstallationRow
                installation={installation}
                onForget={installation.store === "Manual" ? onForget : undefined}
                key={installation.store + "-" + installation.root}
              />
            ))
          ) : (
            <div className="empty-installation">
              <HardDrive size={20} />
              <span>{t("Si lo tienes instalado, elige su carpeta.")}</span>
            </div>
          )}
        </div>

        <div className="card-actions">
          <button
            className="secondary-button"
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
          {installed && (
            <button className="secondary-button" type="button" disabled={busy}
              onClick={() => onRestore(installed.root)}>
              <RotateCcw size={16} />
              {t("Restaurar originales")}
            </button>
          )}
          <button
            className="secondary-button"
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
  onForget,
}: {
  installation: InstallationCandidate;
  onForget?: () => void;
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
      {onForget && (
        <button type="button" className="forget-installation" onClick={onForget}
          aria-label={t("Olvidar carpeta") + ": " + installation.root} title={t("Olvidar carpeta")}>
          <X size={14} />
        </button>
      )}
    </div>
  );
}

function collectionMark(productId: ProductSlot["id"]): string {
  if (productId === "kh-1.5-2.5") return "1.5+2.5";
  if (productId === "kh-2.8") return "2.8";
  return "III";
}

export default App;
