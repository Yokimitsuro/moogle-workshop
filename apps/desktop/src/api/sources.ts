import { invokeImport, type ImportOperation } from "./operations";
import { t } from "../i18n";
import { hasExtension, modExtensions } from "../shared/modFiles";
import type { ExternalDownloadResponse, PakSourceReview, RepositoryReview } from "../types";
import { isDesktopRuntime } from "./runtime";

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
  return !hasExtension(new URL(url).pathname, modExtensions);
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
  token: string,
  answers: {
    /** The game to import, when the mod does not say it or has several. */
    game: string | null;
    /** The games that get the mod, when it works in several. */
    places: string[];
    /** The optional parts that are downloaded and turned on. */
    options: string[];
    /** Another game of the same collection comes after this one. */
    more: boolean;
    /** The name of the profile that a seed gets. */
    profile: string | null;
  },
  riskAccepted: boolean,
  operation: ImportOperation,
): Promise<ExternalDownloadResponse> {
  if (!isDesktopRuntime()) {
    throw new Error(t("Importar el repositorio requiere abrir la aplicación de escritorio."));
  }
  return invokeImport<ExternalDownloadResponse>("import_reviewed_repository", { token, answers, riskAccepted }, operation);
}
