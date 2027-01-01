import { invoke } from "@tauri-apps/api/core";
import { reorderProfileMods, type ModMoveDirection, type MovedMod } from "../features/profiles/modOrder";
import { t } from "../i18n";
import { changeOption } from "../shared/optionGroups";
import type { FolderMod, ModClash, ProfileModOptionSummary, ProfileProductId, ProfileState, ResolutionReport } from "../types";
import { isDesktopRuntime } from "./runtime";

let browserProfiles: ProfileState = {
  activeProfile: null,
  profiles: [],
};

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
      "kh-mom": "pc-melody-of-memory",
      "kh-days-port": "pc-days-port",
      "kh-coded-port": "pc-coded-port",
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

export async function setProfileInstallation(profileId: string, root: string | null): Promise<ProfileState> {
  if (!isDesktopRuntime()) {
    browserProfiles = { ...browserProfiles, profiles: browserProfiles.profiles.map(
      (profile) => profile.id === profileId ? { ...profile, installation: root } : profile,
    ) };
    return browserProfiles;
  }
  return invoke<ProfileState>("set_profile_installation", { profileId, root });
}

export async function setProfileOwnSaves(profileId: string, ownSaves: boolean): Promise<ProfileState> {
  if (!isDesktopRuntime()) {
    browserProfiles = { ...browserProfiles, profiles: browserProfiles.profiles.map(
      (profile) => profile.id === profileId ? { ...profile, ownSaves } : profile,
    ) };
    return browserProfiles;
  }
  return invoke<ProfileState>("set_profile_own_saves", { profileId, ownSaves });
}

/** The mods that the player put in the folder of a game. */
export async function loadFolderMods(root: string): Promise<FolderMod[]> {
  return isDesktopRuntime() ? invoke<FolderMod[]>("game_folder_mods", { root }) : [];
}

export async function setProfileFolderModEnabled(
  profileId: string,
  folder: string,
  enabled: boolean,
): Promise<ProfileState> {
  return invoke<ProfileState>("set_profile_folder_mod_enabled", { profileId, folder, enabled });
}

export async function deleteModProfile(profileId: string, deleteSaves: boolean): Promise<ProfileState> {
  if (!isDesktopRuntime()) {
    browserProfiles = {
      activeProfile: browserProfiles.activeProfile === profileId ? null : browserProfiles.activeProfile,
      profiles: browserProfiles.profiles.filter((profile) => profile.id !== profileId),
    };
    return browserProfiles;
  }
  return invoke<ProfileState>("delete_profile", { profileId, deleteSaves });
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
  options: string[],
): Promise<ProfileState> {
  return invoke<ProfileState>("assign_profile_mod", {
    profileId,
    modId,
    version,
    variantId,
    options,
  });
}

export async function unassignModFromProfile(profileId: string, modId: string): Promise<ProfileState> {
  return invoke<ProfileState>("unassign_profile_mod", { profileId, modId });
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

function withOption(options: ProfileModOptionSummary[], id: string, enabled: boolean) {
  const on = options.filter((option) => option.enabled).map((option) => option.id);
  const chosen = changeOption(options, on, id, enabled);
  return options.map((option) => ({ ...option, enabled: chosen.includes(option.id) }));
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
          options: withOption(mod.options ?? [], optionId, enabled),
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

/** `folders` are the mods of the folder of the game, in the order that the player sees. */
export async function moveProfileMod(
  profileId: string,
  moved: MovedMod,
  direction: ModMoveDirection,
  folders: string[],
): Promise<ProfileState> {
  if (!isDesktopRuntime()) {
    const profiles = browserProfiles.profiles.map((profile) => {
      if (profile.id !== profileId || !("package" in moved)) return profile;
      return {
        ...profile,
        mods: reorderProfileMods(profile.mods, moved.package, direction),
      };
    });
    browserProfiles = { ...browserProfiles, profiles };
    return browserProfiles;
  }
  return invoke<ProfileState>("move_profile_mod", {
    profileId,
    moved,
    direction,
    folders,
  });
}

/** The enabled mods of a profile that lose something because another one changes the same files. */
export async function loadModClashes(profileId: string): Promise<ModClash[]> {
  return isDesktopRuntime() ? invoke<ModClash[]>("profile_clashes", { profileId }) : [];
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
