use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use moogle_mod_package::{ModManifest, ModPackage, OperationSpec, PackageLimits};
use moogle_profile_planner::package_record;
use serde::Serialize;
use tauri_plugin_opener::OpenerExt;

use super::origin::split_origin;
use super::store::{app_library_store, package_key};
use crate::profiles::plan::plan_target_preview;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModPresentation {
    description: Option<String>,
    repository_url: Option<String>,
    icon: Option<String>,
    previews: Vec<String>,
}

fn image_url(image: moogle_mod_package::PresentationImage) -> String {
    format!(
        "data:{};base64,{}",
        image.mime,
        STANDARD.encode(image.bytes)
    )
}

#[tauri::command]
pub async fn get_mod_presentation(
    app: tauri::AppHandle,
    mod_id: String,
    version: String,
    include_previews: bool,
) -> Result<ModPresentation, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let package = registered_package(&app, mod_id, version)?;
        let presentation = package
            .presentation(include_previews)
            .map_err(|error| error.to_string())?;
        let (description, origin) =
            split_origin(package.manifest().description.as_deref().unwrap_or(""));
        Ok(ModPresentation {
            description: (!description.is_empty())
                .then(|| description.chars().take(16_384).collect()),
            repository_url: origin.map(|origin| origin.url),
            icon: presentation.icon.map(image_url),
            previews: presentation.previews.into_iter().map(image_url).collect(),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

fn registered_package(
    app: &tauri::AppHandle,
    mod_id: String,
    version: String,
) -> Result<ModPackage, String> {
    let key = package_key(mod_id, version)?;
    let library = app_library_store(app)?
        .load()
        .map_err(|error| error.to_string())?;
    let record = library
        .packages
        .iter()
        .find(|record| record.key == key)
        .ok_or("Mod not found")?;
    let package = ModPackage::open(&record.path, &PackageLimits::default())
        .map_err(|error| error.to_string())?;
    if package_record(&package) != *record {
        return Err("Package metadata changed".into());
    }
    Ok(package)
}

#[tauri::command]
pub async fn open_mod_repository(
    app: tauri::AppHandle,
    mod_id: String,
    version: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let package = registered_package(&app, mod_id, version)?;
        let (_, origin) = split_origin(package.manifest().description.as_deref().unwrap_or(""));
        let origin = origin.ok_or("No HTTPS repository is recorded for this mod")?;
        // Click-only, package-bound URL. Never accept an executable or arbitrary URL from the UI.
        app.opener()
            .open_url(origin.url, None::<&str>)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModFile {
    kind: &'static str,
    target: String,
    variant: String,
}

#[derive(Serialize)]
pub struct ModFilePage {
    total: usize,
    offset: usize,
    files: Vec<ModFile>,
}

fn file_page(manifest: &ModManifest, offset: usize) -> ModFilePage {
    let total = manifest
        .variants
        .iter()
        .map(|variant| {
            variant.operations.len()
                + variant
                    .optional_groups
                    .iter()
                    .map(|group| group.operations.len())
                    .sum::<usize>()
        })
        .sum();
    let files = manifest
        .variants
        .iter()
        .flat_map(|variant| {
            variant
                .operations
                .iter()
                .chain(
                    variant
                        .optional_groups
                        .iter()
                        .flat_map(|group| group.operations.iter()),
                )
                .map(move |operation| (variant, operation))
        })
        .skip(offset)
        .take(100)
        .map(|(variant, operation)| ModFile {
            kind: match operation {
                OperationSpec::Replace { .. } => "replace",
                OperationSpec::CopyOriginal { .. } => "copy_original",
                OperationSpec::Add { .. } => "add",
                OperationSpec::Remove { .. } => "remove",
                OperationSpec::ListPatch { .. } => "list_patch",
                OperationSpec::ListPatchSet { .. } => "list_patch",
                OperationSpec::Transform { .. } => "transform",
            },
            target: plan_target_preview(&operation.target()).value,
            variant: variant.id.clone(),
        })
        .collect();
    ModFilePage {
        total,
        offset,
        files,
    }
}

#[tauri::command]
pub async fn get_mod_files(
    app: tauri::AppHandle,
    mod_id: String,
    version: String,
    offset: usize,
) -> Result<ModFilePage, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let package = registered_package(&app, mod_id, version)?;
        Ok(file_page(package.manifest(), offset))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use moogle_domain::{
        AssetKey, AssetNamespace, AssetPartition, Digest, GameId, ModId, VirtualPath,
    };
    use moogle_mod_package::{OpaqueTarget, PathTarget, TargetSpec, VariantManifest};

    use super::*;

    #[test]
    fn file_pages_are_bounded_and_show_targets_not_package_sources() {
        let target = || {
            TargetSpec::Path(PathTarget {
                path: VirtualPath::new("game/asset.bin").unwrap(),
                partition: Some(AssetPartition::new("kh1_second").unwrap()),
            })
        };
        let mut operations = vec![
            OperationSpec::Replace {
                target: target(),
                source: VirtualPath::new("content/000.bin").unwrap(),
                size: 0,
                sha256: Digest::new([0; 32]),
                if_target_exists: false,
            },
            OperationSpec::Add {
                target: target(),
                source: VirtualPath::new("content/001.bin").unwrap(),
                size: 0,
                sha256: Digest::new([0; 32]),
                if_target_exists: false,
            },
            OperationSpec::Remove {
                target: TargetSpec::Opaque(OpaqueTarget {
                    namespace: AssetNamespace::new("table").unwrap(),
                    key: AssetKey::new("entry-42").unwrap(),
                }),
                if_target_exists: false,
            },
        ];
        operations.extend((3..205).map(|index| OperationSpec::Remove {
            target: TargetSpec::Path(PathTarget {
                path: VirtualPath::new(format!("game/{index}.bin")).unwrap(),
                partition: None,
            }),
            if_target_exists: false,
        }));
        let mut manifest = ModManifest {
            format_version: 2,
            id: ModId::new("test.presentation").unwrap(),
            name: "Fixture".into(),
            version: "1.0.0".parse().unwrap(),
            authors: vec!["Test".into()],
            description: None,
            license: None,
            dependencies: vec![],
            conflicts: vec![],
            variants: vec![VariantManifest {
                id: "kh1".into(),
                games: vec![GameId::new("kh1-final-mix").unwrap()],
                editions: vec![],
                stores: vec![],
                builds: vec![],
                operations,
                optional_groups: Vec::new(),
            }],
        };
        let first = file_page(&manifest, 0);
        assert_eq!(first.total, 205);
        assert_eq!(first.files.len(), 100);
        assert_eq!(first.files[0].kind, "replace");
        assert_eq!(
            first.files[0].target,
            "game/asset.bin (package: kh1_second)"
        );
        assert_eq!(first.files[1].kind, "add");
        assert_eq!(first.files[2].kind, "remove");
        assert_eq!(first.files[2].target, "table:entry-42");
        let second = file_page(&manifest, 100);
        assert_eq!(second.files.len(), 100);
        assert_eq!(second.files[0].target, "game/100.bin");
        let last = file_page(&manifest, 200);
        assert_eq!(last.files.len(), 5);
        assert_eq!(last.offset, 200);
        assert!(file_page(&manifest, usize::MAX).files.is_empty());
        manifest.variants.clear();
        assert_eq!(file_page(&manifest, 0).total, 0);
    }
}
