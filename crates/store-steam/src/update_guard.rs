//! Conservative, bounded app-manifest check. Never writes to Steam.
use crate::catalog::steam_products;
use crate::manifest::{inspect_product, read_limited_utf8};
use crate::report::SteamProductInstallation;
use moogle_domain::HostPlatform;
use std::path::{Path, PathBuf};

const MAX_MANIFEST: u64 = 1024 * 1024;

/// A collection of Steam, with the text of its manifest when it was read.
pub(crate) struct InstalledProduct {
    pub(crate) app_id: &'static str,
    pub(crate) steamapps: PathBuf,
    installation: SteamProductInstallation,
    manifest: PathBuf,
    text: String,
}

/// The collection that Steam has in this folder. `None` when it is not a folder of Steam.
pub(crate) fn installed_product(root: &Path) -> Result<Option<InstalledProduct>, String> {
    let named = |folder: &Path, name: &str| {
        folder
            .file_name()
            .is_some_and(|found| found.eq_ignore_ascii_case(name))
    };
    let Some(common) = root.parent().filter(|folder| named(folder, "common")) else {
        return Ok(None);
    };
    let Some(steamapps) = common.parent().filter(|folder| named(folder, "steamapps")) else {
        return Ok(None);
    };
    let canonical = root.canonicalize().map_err(|e| e.to_string())?;
    for (product, app_id) in steam_products() {
        let manifest = steamapps.join(format!("appmanifest_{app_id}.acf"));
        if !manifest.try_exists().map_err(|e| e.to_string())? {
            continue;
        }
        let text = read_limited_utf8(&manifest, MAX_MANIFEST).map_err(|e| e.to_string())?;
        let installation = inspect_product(
            &HostPlatform::Windows,
            steamapps,
            &manifest,
            (product, app_id),
            MAX_MANIFEST,
        )
        .map_err(|e| e.to_string())?;
        let found = installation.root.canonicalize();
        if found.map_err(|e| e.to_string())? == canonical {
            return Ok(Some(InstalledProduct {
                app_id,
                steamapps: steamapps.to_owned(),
                installation,
                manifest,
                text,
            }));
        }
    }
    Err(
        "Cannot verify the Steam manifest for this installation. No game files were changed."
            .into(),
    )
}

/// Returns the exact manifest snapshot for known Steam installations.
/// The caller can compare it again before writing. An open Steam client is fine;
/// unrecognized/pending manifest states are not treated as an idle installation.
pub fn ensure_installation_idle(root: &Path) -> Result<Option<String>, String> {
    let Some(product) = installed_product(root)? else {
        return Ok(None);
    };
    if product.installation.state_flags.as_deref() != Some("4") {
        return Err("Steam has a pending or unrecognized installation state. Finish or cancel updates/verification for this game before playing with mods. Steam can remain open.".into());
    }
    // Refuse unfinished download/staging metadata, even if StateFlags is stale.
    let (progress, _) = keyvalues_serde::from_str_with_key::<TransferState>(&product.text)
        .map_err(|e| e.to_string())?;
    for (total, done) in [
        (progress.bytes_to_download, progress.bytes_downloaded),
        (progress.bytes_to_stage, progress.bytes_staged),
    ] {
        let number = |text: Option<String>| -> Result<u64, String> {
            text.unwrap_or_else(|| "0".into())
                .parse()
                .map_err(|_| "Invalid Steam transfer metadata".into())
        };
        if number(total)? > number(done)? {
            return Err("Steam has unfinished game downloads or staging. Finish or cancel them first; Steam itself can remain open.".into());
        }
    }
    let now = read_limited_utf8(&product.manifest, MAX_MANIFEST).map_err(|e| e.to_string())?;
    if now != product.text {
        return Err("Steam changed the game manifest during verification. Try again when the update has finished.".into());
    }
    Ok(Some(product.text))
}

#[derive(serde::Deserialize)]
struct TransferState {
    #[serde(rename = "BytesToDownload", default)]
    bytes_to_download: Option<String>,
    #[serde(rename = "BytesDownloaded", default)]
    bytes_downloaded: Option<String>,
    #[serde(rename = "BytesToStage", default)]
    bytes_to_stage: Option<String>,
    #[serde(rename = "BytesStaged", default)]
    bytes_staged: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn idle_steam_is_allowed_but_updates_missing_and_invalid_manifests_are_not() {
        let temp = tempfile::tempdir().unwrap();
        let steamapps = temp.path().join("steamapps");
        let game = steamapps.join("common/Collection");
        fs::create_dir_all(&game).unwrap();
        let manifest = steamapps.join("appmanifest_2552430.acf");
        assert!(ensure_installation_idle(&game).is_err());
        for (state, remaining, allowed) in [
            ("4", "0", true),
            ("4", "10", false),
            ("1024", "0", false),
            ("bad", "0", false),
        ] {
            fs::write(
                &manifest,
                format!(
                    r#""AppState" {{
                "appid" "2552430" "installdir" "Collection" "buildid" "123"
                "StateFlags" "{state}" "BytesToDownload" "{remaining}" "BytesDownloaded" "0"
            }}"#
                ),
            )
            .unwrap();
            assert_eq!(ensure_installation_idle(&game).is_ok(), allowed);
        }
        fs::write(&manifest, "bad syntax").unwrap();
        assert!(ensure_installation_idle(&game).is_err());
        // An unrelated manual installation is not treated as Steam.
        assert_eq!(ensure_installation_idle(temp.path()).unwrap(), None);
    }
}
