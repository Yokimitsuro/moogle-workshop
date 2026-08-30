import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  DiscoveryResponse,
  ExternalDownloadResponse,
  ManualValidationResponse,
  ModSummary,
  PatchPlanPreview,
  ProfileState,
  ResolutionReport,
  ProductSlot,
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

export async function chooseInstallationRoot(): Promise<string | null> {
  if (!isDesktopRuntime()) {
    return null;
  }
  const selected = await open({
    directory: true,
    multiple: false,
    title: "Selecciona la carpeta de instalación",
  });
  return typeof selected === "string" ? selected : null;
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

export async function chooseModPackage(): Promise<string | null> {
  if (!isDesktopRuntime()) {
    return null;
  }
  const selected = await open({
    directory: false,
    multiple: false,
    title: "Importa un paquete de Moogle Workshop",
    filters: [
      { name: "Moogle Workshop mod package", extensions: ["khmod"] },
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

export async function importModPackage(path: string): Promise<ModSummary> {
  return invoke<ModSummary>("import_mod_package", { path });
}

export async function downloadExternalSource(
  url: string,
  riskAccepted: boolean,
): Promise<ExternalDownloadResponse> {
  if (!isDesktopRuntime()) {
    const isPak = new URL(url).pathname.toLowerCase().endsWith(".pak");
    const isRepository = classifyPreviewRepository(url);
    return {
      kind: isRepository ? "git-repository" : isPak ? "kh3-pak" : "khmod",
      state: isPak ? "quarantined" : "imported",
      path: isPak
        ? "C:\\Moogle Workshop\\quarantine\\a84f…9c21.pak"
        : "C:\\Moogle Workshop\\quarantine\\a84f…9c21.khmod",
      sha256: "a84f5c019ac95d1b1f72cfe428af47ab7bcb9d7ec876b1de74c22f0e9c219c21",
      size: isPak ? 48_318_464 : 8_388_608,
      reused: false,
      verified: !isPak,
      importedMod: null,
    };
  }
  return invoke<ExternalDownloadResponse>("download_external_source", {
    url,
    riskAccepted,
  });
}

function classifyPreviewRepository(url: string): boolean {
  const path = new URL(url).pathname.toLowerCase();
  return ![".khmod", ".pak", ".kh1pcpatch", ".kh2pcpatch", ".compcpatch", ".bbspcpatch", ".dddpcpatch"]
    .some((extension) => path.endsWith(extension));
}

export async function removeModPackage(
  modId: string,
  version: string,
): Promise<ModSummary[]> {
  return invoke<ModSummary[]>("remove_mod_package", { modId, version });
}

export async function loadProfileState(): Promise<ProfileState> {
  if (!isDesktopRuntime()) {
    return browserProfiles;
  }
  return invoke<ProfileState>("load_profile_state");
}

export async function createModProfile(
  productId: ProductSlot["id"],
): Promise<ProfileState> {
  if (!isDesktopRuntime()) {
    const names: Record<ProductSlot["id"], string> = {
      "kh-1.5-2.5": "Perfil KH 1.5+2.5",
      "kh-2.8": "Perfil KH 2.8",
      kh3: "Perfil KH3",
    };
    const editions: Record<ProductSlot["id"], string> = {
      "kh-1.5-2.5": "pc-hd-1.5-2.5",
      "kh-2.8": "pc-hd-2.8",
      kh3: "pc-kh3-remind",
    };
    const id = crypto.randomUUID();
    browserProfiles = {
      activeProfile: id,
      profiles: [
        ...browserProfiles.profiles,
        {
          id,
          name: names[productId],
          productId,
          edition: editions[productId],
          mods: [],
        },
      ],
    };
    return browserProfiles;
  }
  return invoke<ProfileState>("create_profile", { productId });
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

export async function moveProfileMod(
  profileId: string,
  modId: string,
  direction: "earlier" | "later",
): Promise<ProfileState> {
  if (!isDesktopRuntime()) {
    const profiles = browserProfiles.profiles.map((profile) => {
      if (profile.id !== profileId) return profile;
      const mods = [...profile.mods].sort((left, right) => left.priority - right.priority);
      const index = mods.findIndex((mod) => mod.id === modId);
      const target = direction === "earlier" ? index - 1 : index + 1;
      if (index >= 0 && target >= 0 && target < mods.length) {
        [mods[index], mods[target]] = [mods[target], mods[index]];
      }
      return {
        ...profile,
        mods: mods.map((mod, priority) => ({ ...mod, priority })),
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
          .sort((left, right) => left.priority - right.priority)
          .map((mod) => ({
            package: { mod_id: mod.id, version: mod.version },
            variantId: mod.variantId,
            priority: mod.priority,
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
