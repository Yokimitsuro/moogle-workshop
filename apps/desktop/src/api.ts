import { t } from "./i18n";
import { reorderProfileMods, type ModMoveDirection } from "./modOrder";
import { invokeImport, type ImportOperation } from "./importOperation";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  Catalog,
  CatalogDetails,
  DiscoveryResponse,
  ThemeArt,
  ExternalDownloadResponse,
  RepositoryReview,
  InstallationCandidate,
  LaunchResponse,
  KhMelonMixProgress,
  KhMelonMixStatus,
  KhMelonMixUpdateStatus,
  ManualValidationResponse,
  ModSummary,
  PatchPlanPreview,
  ProfileState,
  ResolutionReport,
  ProductSlot,
  PakSourceReview,
  ProfileProductId,
} from "./types";

const browserPreview: DiscoveryResponse = {
  detectedCount: 0,
  warnings: [],
  products: [
    {
      id: "kh-1.5-2.5",
      displayName: "KINGDOM HEARTS -HD 1.5+2.5 ReMIX-",
      games: [
        "kh1-final-mix",
        "kh-re-chain-of-memories",
        "kh2-final-mix",
        "kh-birth-by-sleep-final-mix",
      ],
      installations: [],
    },
    {
      id: "kh-2.8",
      displayName: "KINGDOM HEARTS HD 2.8 Final Chapter Prologue",
      games: ["kh-dream-drop-distance-hd", "kh-0.2-birth-by-sleep"],
      installations: [],
    },
    {
      id: "kh3",
      displayName: "KINGDOM HEARTS III + Re Mind",
      games: ["kh3-remind"],
      installations: [],
    },
  ],
};

let browserProfiles: ProfileState = {
  activeProfile: null,
  profiles: [],
};

function isDesktopRuntime(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

export async function discoverInstallations(): Promise<DiscoveryResponse> {
  if (!isDesktopRuntime()) {
    return browserPreview;
  }
  return invoke<DiscoveryResponse>("discover_installations");
}

export async function getModCatalog(refresh: boolean): Promise<Catalog> {
  if (!isDesktopRuntime()) return { mods: [], complete: true };
  return invoke<Catalog>("mod_catalog", { refresh });
}

export async function getCatalogDetails(repository: string): Promise<CatalogDetails> {
  if (!isDesktopRuntime()) return { icon: null, importable: true };
  return invoke<CatalogDetails>("mod_catalog_details", { repository });
}

export async function openCatalogMod(repository: string): Promise<void> {
  if (isDesktopRuntime()) await invoke("open_catalog_mod", { repository });
}

export async function getThemeArt(theme: string, installations: string[] | null): Promise<ThemeArt | null> {
  if (!isDesktopRuntime()) return null;
  return invoke<ThemeArt | null>("get_theme_art", { theme, installations });
}

export async function chooseInstallationRoot(): Promise<string | null> {
  if (!isDesktopRuntime()) {
    return null;
  }
  const selected = await open({
    directory: true,
    multiple: false,
    title: t("Selecciona la carpeta de instalación"),
  });
  return typeof selected === "string" ? selected : null;
}

export async function chooseKhMelonMixRomDirectory(): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  const selected = await open({
    directory: true,
    multiple: false,
    title: t("Selecciona la carpeta que contiene days.nds o recoded.nds"),
  });
  return typeof selected === "string" ? selected : null;
}

export async function chooseKhMelonMixInstallDirectory(): Promise<string | null> {
  if (!isDesktopRuntime()) return null;
  const selected = await open({
    directory: true,
    multiple: false,
    title: t("Selecciona una carpeta vacía para KHMelonMix"),
  });
  return typeof selected === "string" ? selected : null;
}

export async function getKhMelonMixStatus(root: string | null): Promise<KhMelonMixStatus> {
  if (!isDesktopRuntime()) {
    return {
      supported: true,
      configured: false,
      installationMode: null,
      version: "0.9.3",
      installationRoot: root ?? "",
      executablePath: root ? `${root}\\Image\\melon\\MelonMix.exe` : "",
      installed: false,
      managed: false,
      needsReplacementConfirmation: false,
      romDirectory: null,
      daysAvailable: false,
      recodedAvailable: false,
      assetsInstalled: false,
      issue: null,
    };
  }
  return invoke<KhMelonMixStatus>("khmelonmix_status", { root });
}

export async function setKhMelonMixRomDirectory(
  directory: string,
): Promise<KhMelonMixStatus> {
  return invoke<KhMelonMixStatus>("set_khmelonmix_rom_directory", { directory });
}

export async function getKhMelonMixUpdateStatus(): Promise<KhMelonMixUpdateStatus> {
  return invoke<KhMelonMixUpdateStatus>("khmelonmix_update_status");
}

export async function openKhMelonMixAssetsDownload(): Promise<void> {
  return invoke("open_khmelonmix_assets_download");
}

export async function getKhMelonMixProgress(): Promise<KhMelonMixProgress | null> {
  return invoke<KhMelonMixProgress | null>("khmelonmix_progress");
}

export async function installKhMelonMix(
  root: string,
  mode: "standalone" | "collection",
  confirmedReplacement: boolean,
  operationId: string,
): Promise<KhMelonMixStatus> {
  return invoke<KhMelonMixStatus>("install_khmelonmix", {
    root,
    mode,
    confirmedReplacement,
    operationId,
  });
}

export async function removeKhMelonMix(
  operationId: string,
): Promise<KhMelonMixStatus> {
  return invoke<KhMelonMixStatus>("remove_khmelonmix", { operationId });
}

export async function installKhMelonMixAssets(
  operationId: string,
): Promise<KhMelonMixStatus> {
  return invoke<KhMelonMixStatus>("install_khmelonmix_assets", { operationId });
}

export async function cancelKhMelonMixOperation(operationId: string): Promise<void> {
  return invoke("cancel_khmelonmix_operation", { operationId });
}

export async function launchKhMelonMix(game: "days" | "recoded"): Promise<void> {
  return invoke("launch_khmelonmix", { game });
}

export async function validateManualInstallation(
  productId: ProductSlot["id"],
  root: string,
): Promise<ManualValidationResponse> {
  return invoke<ManualValidationResponse>("validate_manual_installation", {
    productId,
    root,
  });
}

export async function launchGame(
  productId: ProductSlot["id"],
  gameId: string,
  installation: InstallationCandidate,
): Promise<LaunchResponse> {
  if (!isDesktopRuntime()) {
    return {
      productId,
      gameId,
      method: "executable",
      target: installation.root,
    };
  }
  return invoke<LaunchResponse>("launch_game", {
    productId,
    gameId,
    root: installation.root,
  });
}

export async function chooseModPackage(): Promise<string | null> {
  if (!isDesktopRuntime()) {
    return null;
  }
  const selected = await open({
    directory: false,
    multiple: false,
    title: t("Importa un paquete o archivo de mod"),
    filters: [
      {
        name: "Mod package, legacy archive, or Unreal PAK",
        extensions: [
          "khmod",
          "zip",
          "pak",
          "kh1pcpatch",
          "kh2pcpatch",
          "compcpatch",
          "bbspcpatch",
          "dddpcpatch",
        ],
      },
    ],
  });
  return typeof selected === "string" ? selected : null;
}

export async function inspectModPackage(path: string): Promise<ModSummary> {
  return invoke<ModSummary>("inspect_mod_package", { path });
}

export async function loadModLibrary(): Promise<ModSummary[]> {
  if (!isDesktopRuntime()) {
    return [];
  }
  return invoke<ModSummary[]>("load_mod_library");
}

export async function importModPackage(path: string, operation: ImportOperation): Promise<ModSummary> {
  return invokeImport<ModSummary>("import_mod_package", { path }, operation);
}

export async function downloadExternalSource(
  url: string,
  selectedGame: string | null,
  riskAccepted: boolean,
  operation: ImportOperation,
): Promise<ExternalDownloadResponse> {
  if (!isDesktopRuntime()) {
    const isPak = new URL(url).pathname.toLowerCase().endsWith(".pak");
    const isRepository = classifyPreviewRepository(url);
    return {
      kind: isRepository ? "git-repository" : isPak ? "unreal-pak" : "khmod",
      state: "imported",
      path: isPak
        ? "C:\\Moogle Workshop\\quarantine\\a84f…9c21.pak"
        : "C:\\Moogle Workshop\\quarantine\\a84f…9c21.khmod",
      sha256: "a84f5c019ac95d1b1f72cfe428af47ab7bcb9d7ec876b1de74c22f0e9c219c21",
      size: isPak ? 48_318_464 : 8_388_608,
      reused: false,
      verified: true,
      importedMod: null,
      importedDependencies: [],
    };
  }
  return invokeImport<ExternalDownloadResponse>("download_external_source", {
    url,
    selectedGame,
    riskAccepted,
  }, operation);
}

function classifyPreviewRepository(url: string): boolean {
  const path = new URL(url).pathname.toLowerCase();
  return ![".khmod", ".pak", ".kh1pcpatch", ".kh2pcpatch", ".compcpatch", ".bbspcpatch", ".dddpcpatch"]
    .some((extension) => path.endsWith(extension));
}

export async function inspectRepositorySource(
  url: string, riskAccepted: boolean, operation: ImportOperation,
): Promise<RepositoryReview> {
  if (!isDesktopRuntime()) {
    throw new Error(t("Leer el mod.yml remoto requiere abrir la aplicación de escritorio."));
  }
  return invokeImport<RepositoryReview>("inspect_repository_source", { url, riskAccepted }, operation);
}

export async function inspectLegacyArchiveSource(
  path: string, operation: ImportOperation,
): Promise<RepositoryReview> {
  if (!isDesktopRuntime()) {
    throw new Error(t("La revisión de archivos ZIP requiere la aplicación de escritorio."));
  }
  return invokeImport<RepositoryReview>("inspect_legacy_archive_source", { path }, operation);
}

export async function inspectLegacyArchiveUrlSource(
  url: string, riskAccepted: boolean, operation: ImportOperation,
): Promise<RepositoryReview> {
  if (!isDesktopRuntime()) {
    throw new Error(t("La revisión de archivos legacy requiere la aplicación de escritorio."));
  }
  return invokeImport<RepositoryReview>("inspect_legacy_archive_url_source", {
    url, riskAccepted,
  }, operation);
}

export async function inspectLocalPakSource(
  path: string, operation: ImportOperation,
): Promise<PakSourceReview> {
  if (!isDesktopRuntime()) {
    throw new Error(t("La revisión de archivos PAK requiere la aplicación de escritorio."));
  }
  return invokeImport<PakSourceReview>("inspect_local_pak_source", { path }, operation);
}

export async function importLocalPakSource(
  path: string,
  expectedSha256: string,
  selectedGame: string,
  riskAccepted: boolean,
  operation: ImportOperation,
): Promise<ExternalDownloadResponse> {
  return invokeImport<ExternalDownloadResponse>("import_local_pak_source", {
    path,
    expectedSha256,
    selectedGame,
    riskAccepted,
  }, operation);
}

export async function importReviewedRepository(
  token: string, selectedGame: string | null, riskAccepted: boolean, operation: ImportOperation,
): Promise<ExternalDownloadResponse> {
  if (!isDesktopRuntime()) {
    throw new Error(t("Importar el repositorio requiere abrir la aplicación de escritorio."));
  }
  return invokeImport<ExternalDownloadResponse>("import_reviewed_repository", {
    token, selectedGame, riskAccepted,
  }, operation);
}


export async function removeModPackage(
  modId: string,
  version: string,
  confirmedProfileIds: string[],
): Promise<{ mods: ModSummary[]; profiles: ProfileState }> {
  return invoke("remove_mod_package", { modId, version, confirmedProfileIds });
}

export async function unassignModFromProfile(profileId: string, modId: string): Promise<ProfileState> {
  return invoke<ProfileState>("unassign_profile_mod", { profileId, modId });
}

export async function loadProfileState(): Promise<ProfileState> {
  if (!isDesktopRuntime()) {
    return browserProfiles;
  }
  return invoke<ProfileState>("load_profile_state");
}

export async function createModProfile(
  productId: ProfileProductId,
  gameId: string,
  gameName: string,
): Promise<ProfileState> {
  if (!isDesktopRuntime()) {
    const editions: Record<ProfileProductId, string> = {
      "kh-1.5-2.5": "pc-hd-1.5-2.5",
      "kh-2.8": "pc-hd-2.8",
      kh3: "pc-kh3-remind",
      khmelonmix: "khmelonmix-ds",
    };
    const id = crypto.randomUUID();
    browserProfiles = {
      activeProfile: id,
      profiles: [
        ...browserProfiles.profiles,
        {
          id,
          name: t("Perfil ") + gameName,
          productId,
          gameId,
          edition: editions[productId],
          mods: [],
        },
      ],
    };
    return browserProfiles;
  }
  return invoke<ProfileState>("create_profile", { gameId, name: t("Perfil ") + gameName });
}

export async function renameModProfile(profileId: string, name: string): Promise<ProfileState> {
  const normalized = name.trim();
  if (!normalized || new TextEncoder().encode(normalized).length > 256) {
    throw new Error(t("El nombre del perfil debe tener entre 1 y 256 bytes."));
  }
  if (!isDesktopRuntime()) {
    browserProfiles = { ...browserProfiles, profiles: browserProfiles.profiles.map(
      (profile) => profile.id === profileId ? { ...profile, name: normalized } : profile,
    ) };
    return browserProfiles;
  }
  return invoke<ProfileState>("rename_profile", { profileId, name: normalized });
}

export async function deleteModProfile(profileId: string): Promise<ProfileState> {
  if (!isDesktopRuntime()) {
    browserProfiles = {
      activeProfile: browserProfiles.activeProfile === profileId ? null : browserProfiles.activeProfile,
      profiles: browserProfiles.profiles.filter((profile) => profile.id !== profileId),
    };
    return browserProfiles;
  }
  return invoke<ProfileState>("delete_profile", { profileId });
}

export async function activateModProfile(
  profileId: string,
): Promise<ProfileState> {
  if (!isDesktopRuntime()) {
    browserProfiles = { ...browserProfiles, activeProfile: profileId };
    return browserProfiles;
  }
  return invoke<ProfileState>("activate_profile", { profileId });
}

export async function assignModToProfile(
  profileId: string,
  modId: string,
  version: string,
  variantId: string,
): Promise<ProfileState> {
  return invoke<ProfileState>("assign_profile_mod", {
    profileId,
    modId,
    version,
    variantId,
  });
}

export async function setProfileModEnabled(
  profileId: string,
  modId: string,
  enabled: boolean,
): Promise<ProfileState> {
  return invoke<ProfileState>("set_profile_mod_enabled", {
    profileId,
    modId,
    enabled,
  });
}

export async function setProfileModOptionEnabled(
  profileId: string,
  modId: string,
  optionId: string,
  enabled: boolean,
): Promise<ProfileState> {
  if (!isDesktopRuntime()) {
    browserProfiles = {
      ...browserProfiles,
      profiles: browserProfiles.profiles.map((profile) => profile.id !== profileId ? profile : {
        ...profile,
        mods: profile.mods.map((mod) => mod.id !== modId ? mod : {
          ...mod,
          options: (mod.options ?? []).map((option) =>
            option.id === optionId ? { ...option, enabled } : option),
        }),
      }),
    };
    return browserProfiles;
  }
  return invoke<ProfileState>("set_profile_mod_option_enabled", {
    profileId,
    modId,
    optionId,
    enabled,
  });
}

export async function moveProfileMod(
  profileId: string,
  modId: string,
  direction: ModMoveDirection,
): Promise<ProfileState> {
  if (!isDesktopRuntime()) {
    const profiles = browserProfiles.profiles.map((profile) => {
      if (profile.id !== profileId) return profile;
      return {
        ...profile,
        mods: reorderProfileMods(profile.mods, modId, direction),
      };
    });
    browserProfiles = { ...browserProfiles, profiles };
    return browserProfiles;
  }
  return invoke<ProfileState>("move_profile_mod", {
    profileId,
    modId,
    direction,
  });
}

export async function resolveModProfile(
  profileId: string,
): Promise<ResolutionReport> {
  if (!isDesktopRuntime()) {
    const profile = browserProfiles.profiles.find((item) => item.id === profileId);
    return {
      profile: profileId,
      ordered:
        profile?.mods
          .filter((mod) => mod.enabled)
          .sort((left, right) => right.priority - left.priority)
          .map((mod, priority) => ({
            package: { mod_id: mod.id, version: mod.version },
            variantId: mod.variantId,
            priority,
          })) ?? [],
      issues: [],
    };
  }
  return invoke<ResolutionReport>("resolve_profile", { profileId });
}

export async function previewProfilePlan(
  profileId: string,
): Promise<PatchPlanPreview> {
  if (!isDesktopRuntime()) {
    throw new Error(
      "La verificación del PatchPlan requiere ejecutar la aplicación de escritorio",
    );
  }
  return invoke<PatchPlanPreview>("preview_profile_plan", { profileId });
}

export async function readPreviewPage(previewId: string, operationPage: number, conflictPage: number): Promise<PatchPlanPreview> {
  return invoke<PatchPlanPreview>("preview_plan_page", { previewId, operationPage, conflictPage });
}
