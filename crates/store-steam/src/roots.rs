use crate::{DiscoveryLimits, SteamDiscoveryReport, discover_steam};
use moogle_domain::HostPlatform;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Returns conventional and platform-provided Steam roots for the current user.
///
/// Missing directories are harmless and filtered by discovery. On Windows,
/// registered client locations take precedence over conventional defaults.
#[must_use]
fn system_steam_roots(host: &HostPlatform) -> Vec<PathBuf> {
    let home = dirs::home_dir();
    let program_files = std::env::var_os("ProgramFiles").map(PathBuf::from);
    let program_files_x86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
    let registered = windows_registered_roots();
    roots_from_hints(
        host,
        home.as_deref(),
        program_files.as_deref(),
        program_files_x86.as_deref(),
        &registered,
    )
}

/// Discovers Steam products from platform defaults plus optional user roots.
#[must_use]
pub fn discover_steam_auto(
    host: HostPlatform,
    additional_roots: &[PathBuf],
    limits: &DiscoveryLimits,
) -> SteamDiscoveryReport {
    let mut roots = system_steam_roots(&host);
    roots.extend(additional_roots.iter().cloned());
    roots = deduplicate_roots(&host, roots);
    discover_steam(host, &roots, limits)
}

fn roots_from_hints(
    host: &HostPlatform,
    home: Option<&Path>,
    program_files: Option<&Path>,
    program_files_x86: Option<&Path>,
    registered: &[PathBuf],
) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    match host {
        HostPlatform::Windows => {
            roots.extend(registered.iter().cloned());
            if let Some(path) = program_files_x86 {
                roots.push(path.join("Steam"));
            }
            if let Some(path) = program_files {
                roots.push(path.join("Steam"));
            }
        }
        HostPlatform::Linux => {
            if let Some(home) = home {
                roots.push(home.join(".local/share/Steam"));
                roots.push(home.join(".steam/steam"));
                roots.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
                roots.push(home.join(".var/app/com.valvesoftware.Steam/data/Steam"));
            }
        }
        HostPlatform::MacOs => {
            if let Some(home) = home {
                roots.push(home.join("Library/Application Support/Steam"));
            }
        }
        HostPlatform::Other(_) => {}
    }
    deduplicate_roots(host, roots)
}

fn deduplicate_roots(host: &HostPlatform, roots: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = BTreeSet::new();
    let mut unique = Vec::new();
    for root in roots {
        let canonical = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
        let comparison = match host {
            HostPlatform::Windows => canonical.to_string_lossy().to_ascii_lowercase(),
            _ => canonical.to_string_lossy().into_owned(),
        };
        if seen.insert(comparison) {
            unique.push(root);
        }
    }
    unique
}

#[cfg(windows)]
fn windows_registered_roots() -> Vec<PathBuf> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY};

    let mut roots = Vec::new();
    let current_user = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = current_user.open_subkey_with_flags("Software\\Valve\\Steam", KEY_READ) {
        push_registry_value(&key, "SteamPath", &mut roots);
        push_registry_value(&key, "InstallPath", &mut roots);
    }

    let local_machine = RegKey::predef(HKEY_LOCAL_MACHINE);
    for path in [
        "Software\\Valve\\Steam",
        "Software\\WOW6432Node\\Valve\\Steam",
    ] {
        if let Ok(key) = local_machine.open_subkey_with_flags(path, KEY_READ | KEY_WOW64_32KEY) {
            push_registry_value(&key, "InstallPath", &mut roots);
            push_registry_value(&key, "SteamPath", &mut roots);
        }
    }
    roots
}

#[cfg(windows)]
fn push_registry_value(key: &winreg::RegKey, name: &str, roots: &mut Vec<PathBuf>) {
    if let Ok(value) = key.get_value::<String, _>(name)
        && !value.trim().is_empty()
        && value.len() <= 4096
    {
        roots.push(PathBuf::from(value));
    }
}

#[cfg(not(windows))]
fn windows_registered_roots() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_includes_native_and_flatpak_locations() {
        let roots = roots_from_hints(
            &HostPlatform::Linux,
            Some(Path::new("/home/tester")),
            None,
            None,
            &[],
        );
        assert_eq!(
            roots,
            vec![
                PathBuf::from("/home/tester/.local/share/Steam"),
                PathBuf::from("/home/tester/.steam/steam"),
                PathBuf::from("/home/tester/.var/app/com.valvesoftware.Steam/.local/share/Steam"),
                PathBuf::from("/home/tester/.var/app/com.valvesoftware.Steam/data/Steam"),
            ]
        );
    }

    #[test]
    fn macos_uses_the_official_application_support_location() {
        let roots = roots_from_hints(
            &HostPlatform::MacOs,
            Some(Path::new("/Users/tester")),
            None,
            None,
            &[],
        );
        assert_eq!(
            roots,
            vec![PathBuf::from(
                "/Users/tester/Library/Application Support/Steam"
            )]
        );
    }

    #[test]
    fn windows_prefers_registered_locations_and_deduplicates_case() {
        let roots = roots_from_hints(
            &HostPlatform::Windows,
            None,
            Some(Path::new("C:\\Program Files")),
            Some(Path::new("C:\\Program Files (x86)")),
            &[PathBuf::from("D:\\Steam"), PathBuf::from("d:\\steam")],
        );
        assert_eq!(roots[0], PathBuf::from("D:\\Steam"));
        assert_eq!(roots.len(), 3);
    }
}
