import { invokeImport, type ImportOperation } from "../features/sources/importOperation";
import { t } from "../i18n";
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
  const path = new URL(url).pathname.toLowerCase();
  return ![".khmod", ".pak", ".kh1pcpatch", ".kh2pcpatch", ".compcpatch", ".bbspcpatch", ".dddpcpatch", ".days",
    ".recoded"]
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
  source: {
    token: string;
    selectedGame: string | null;
    /** The chosen games, for a mod that works in several. */
    places: string[];
    /** Another game of the same collection comes after this one. */
    more: boolean;
    riskAccepted: boolean;
  },
  operation: ImportOperation,
): Promise<ExternalDownloadResponse> {
  if (!isDesktopRuntime()) {
    throw new Error(t("Importar el repositorio requiere abrir la aplicación de escritorio."));
  }
  return invokeImport<ExternalDownloadResponse>("import_reviewed_repository", source, operation);
}
