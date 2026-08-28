use khmm_domain::HostPlatform;
use khmm_installation_pc::{CandidateState, ValidationReport, validate_product_root};
use khmm_mod_package::{ModPackage, PackageLimits};
use khmm_product_catalog::KH_PRODUCTS;
use khmm_store_epic::{DiscoveryLimits as EpicLimits, EpicDiscoveryReport, discover_epic_auto};
use khmm_store_steam::{DiscoveryLimits as SteamLimits, SteamDiscoveryReport, discover_steam_auto};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiscoveryResponse {
    detected_count: usize,
    products: Vec<ProductSlot>,
    warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProductSlot {
    id: String,
    display_name: String,
    games: Vec<String>,
    installations: Vec<InstallationCandidate>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallationCandidate {
    store: String,
    version: String,
    root: String,
    validation: ValidationDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ValidationDto {
    state: String,
    marker: Option<String>,
    issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ManualValidationResponse {
    product_id: String,
    display_name: String,
    root: String,
    validation: ValidationDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModSummary {
    id: String,
    version: String,
    name: String,
    authors: Vec<String>,
    path: String,
    variants: Vec<ModVariantSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModVariantSummary {
    id: String,
    games: Vec<String>,
    operation_count: usize,
}

#[tauri::command]
fn discover_installations() -> DiscoveryResponse {
    let host = current_host();
    let steam = discover_steam_auto(host.clone(), &[], &SteamLimits::default());
    let epic = discover_epic_auto(host, &[], &EpicLimits::default());
    build_discovery_response(&steam, &epic)
}

#[tauri::command]
fn validate_manual_installation(
    product_id: String,
    root: String,
) -> Result<ManualValidationResponse, String> {
    let report =
        validate_product_root(&product_id, Path::new(&root)).map_err(|error| error.to_string())?;
    Ok(ManualValidationResponse {
        product_id: report.product.id.to_owned(),
        display_name: report.product.display_name.to_owned(),
        root: display_path(&report.root),
        validation: validation_dto(&report),
    })
}

#[tauri::command]
fn inspect_mod_package(path: String) -> Result<ModSummary, String> {
    if path.is_empty() || path.len() > 4096 {
        return Err("La ruta del paquete no es válida".to_owned());
    }
    let path = PathBuf::from(path);
    if !path.is_absolute() || !path.is_file() {
        return Err("El paquete debe ser un archivo local existente".to_owned());
    }
    let package =
        ModPackage::open(&path, &PackageLimits::default()).map_err(|error| error.to_string())?;
    let manifest = package.manifest();
    Ok(ModSummary {
        id: manifest.id.to_string(),
        version: manifest.version.to_string(),
        name: manifest.name.clone(),
        authors: manifest.authors.clone(),
        path: display_path(&path),
        variants: manifest
            .variants
            .iter()
            .map(|variant| ModVariantSummary {
                id: variant.id.to_string(),
                games: variant.games.iter().map(ToString::to_string).collect(),
                operation_count: variant.operations.len(),
            })
            .collect(),
    })
}

fn build_discovery_response(
    steam: &SteamDiscoveryReport,
    epic: &EpicDiscoveryReport,
) -> DiscoveryResponse {
    let products = KH_PRODUCTS
        .iter()
        .map(|product| {
            let mut installations = Vec::new();
            if let Some(installation) = steam
                .installations
                .iter()
                .find(|installation| installation.product.id == product.id)
            {
                installations.push(InstallationCandidate {
                    store: "Steam".to_owned(),
                    version: format!("Build {}", installation.build_id),
                    root: display_path(&installation.root),
                    validation: validation_for(product.id, &installation.root),
                });
            }
            if let Some(installation) = epic
                .installations
                .iter()
                .find(|installation| installation.product.id == product.id)
            {
                installations.push(InstallationCandidate {
                    store: "Epic".to_owned(),
                    version: installation.app_version.clone(),
                    root: display_path(&installation.root),
                    validation: validation_for(product.id, &installation.root),
                });
            }
            ProductSlot {
                id: product.id.to_owned(),
                display_name: product.display_name.to_owned(),
                games: product.games.iter().map(ToString::to_string).collect(),
                installations,
            }
        })
        .collect::<Vec<_>>();
    let detected_count = products
        .iter()
        .filter(|product| !product.installations.is_empty())
        .count();
    let warnings = steam
        .warnings
        .iter()
        .map(|warning| {
            format!(
                "Steam · {} · {}",
                display_path(&warning.path),
                warning.message
            )
        })
        .chain(epic.warnings.iter().map(|warning| {
            format!(
                "Epic · {} · {}",
                display_path(&warning.path),
                warning.message
            )
        }))
        .collect();
    DiscoveryResponse {
        detected_count,
        products,
        warnings,
    }
}

fn validation_for(product_id: &str, root: &Path) -> ValidationDto {
    match validate_product_root(product_id, root) {
        Ok(report) => validation_dto(&report),
        Err(error) => ValidationDto {
            state: "metadata-only".to_owned(),
            marker: None,
            issues: vec![error.to_string()],
        },
    }
}

fn validation_dto(report: &ValidationReport) -> ValidationDto {
    if let Some(marker) = report.matched() {
        return ValidationDto {
            state: "validated".to_owned(),
            marker: Some(display_path(&marker.path)),
            issues: Vec::new(),
        };
    }
    let issues = report
        .candidates
        .iter()
        .map(|candidate| match &candidate.state {
            CandidateState::Missing => {
                format!("No existe {}", candidate.relative_path.as_path().display())
            }
            CandidateState::Rejected(reason) => {
                format!("{}: {reason}", candidate.relative_path.as_path().display())
            }
            CandidateState::Matched(_) => unreachable!("matched marker returned above"),
        })
        .collect();
    ValidationDto {
        state: "not-validated".to_owned(),
        marker: None,
        issues,
    }
}

fn current_host() -> HostPlatform {
    if cfg!(target_os = "windows") {
        HostPlatform::Windows
    } else if cfg!(target_os = "linux") {
        HostPlatform::Linux
    } else if cfg!(target_os = "macos") {
        HostPlatform::MacOs
    } else {
        HostPlatform::Other(std::env::consts::OS.to_owned())
    }
}

fn display_path(path: &Path) -> String {
    let display = path.to_string_lossy();
    if cfg!(target_os = "windows") {
        let windows = display.replace('/', "\\");
        windows
            .strip_prefix(r"\\?\UNC\")
            .map(|path| format!(r"\\{path}"))
            .or_else(|| windows.strip_prefix(r"\\?\").map(ToOwned::to_owned))
            .unwrap_or(windows)
    } else {
        display.into_owned()
    }
}

/// Starts the read-only desktop shell.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            discover_installations,
            validate_manual_installation,
            inspect_mod_package
        ])
        .run(tauri::generate_context!())
        .expect("failed to run KH Mod Manager desktop");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_store_reports_still_return_exactly_three_slots() {
        let response = build_discovery_response(
            &SteamDiscoveryReport::default(),
            &EpicDiscoveryReport::default(),
        );
        assert_eq!(response.products.len(), 3);
        assert_eq!(response.detected_count, 0);
        assert!(
            response
                .products
                .iter()
                .all(|product| product.installations.is_empty())
        );
    }

    #[test]
    fn mod_inspection_rejects_non_absolute_paths_before_opening() {
        assert!(inspect_mod_package("relative.khmod".to_owned()).is_err());
    }
}
