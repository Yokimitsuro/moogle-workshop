use moogle_installation_pc::{CandidateState, ValidationReport, validate_product_root};
use moogle_installed_ports::{PortInstallation, discover_ports};
use moogle_product_catalog::KH_PRODUCTS;
use moogle_store_epic::{DiscoveryLimits as EpicLimits, EpicDiscoveryReport, discover_epic_auto};
use moogle_store_steam::{
    DiscoveryLimits as SteamLimits, SteamDiscoveryReport, discover_steam_auto,
};
use serde::Serialize;
use std::path::Path;

use crate::host::{current_host, display_path};
use crate::port_setup::{Download, way_to_get};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DiscoveryResponse {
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
    download: Option<Download>,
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
pub(super) struct ManualValidationResponse {
    product_id: String,
    display_name: String,
    root: String,
    validation: ValidationDto,
}

#[tauri::command(async)]
pub(super) fn discover_installations() -> DiscoveryResponse {
    let host = current_host();
    let steam = discover_steam_auto(host.clone(), &[], &SteamLimits::default());
    let epic = discover_epic_auto(host, &[], &EpicLimits::default());
    build_discovery_response(&steam, &epic, &discover_ports())
}

#[tauri::command(async)]
pub(crate) fn validate_manual_installation(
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

pub(crate) fn build_discovery_response(
    steam: &SteamDiscoveryReport,
    epic: &EpicDiscoveryReport,
    ports: &[PortInstallation],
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
            let ports = ports.iter().filter(|port| port.product.id == product.id);
            installations.extend(ports.map(|port| InstallationCandidate {
                store: "Port".to_owned(),
                version: port.version.clone(),
                root: display_path(&port.root),
                validation: validation_for(product.id, &port.root),
            }));
            ProductSlot {
                id: product.id.to_owned(),
                display_name: product.display_name.to_owned(),
                games: product.games.iter().map(ToString::to_string).collect(),
                download: way_to_get(product.setup.as_ref()),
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

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_installation_pc::validate_game_executable;

    #[test]
    fn empty_store_reports_still_return_every_slot() {
        let response = build_discovery_response(
            &SteamDiscoveryReport::default(),
            &EpicDiscoveryReport::default(),
            &[],
        );
        assert_eq!(response.products.len(), KH_PRODUCTS.len());
        assert_eq!(response.detected_count, 0);
        assert!(
            response
                .products
                .iter()
                .all(|product| product.installations.is_empty())
        );
    }

    #[test]
    fn an_installed_port_appears_in_its_slot() {
        let folder = tempfile::tempdir().unwrap();
        let product = moogle_product_catalog::product_by_id("kh-days-port").unwrap();
        let port = PortInstallation {
            product,
            root: folder.path().to_owned(),
            version: "0.1.5".into(),
        };
        let steam = SteamDiscoveryReport::default();
        let response = build_discovery_response(&steam, &EpicDiscoveryReport::default(), &[port]);
        assert_eq!(response.detected_count, 1);
        let mut slots = response.products.iter();
        let slot = slots.find(|slot| slot.id == "kh-days-port").unwrap();
        assert_eq!(slot.installations[0].store, "Port");
        assert_eq!(slot.installations[0].version, "0.1.5");
        // An empty folder is found, but it cannot be used.
        assert_eq!(slot.installations[0].validation.state, "not-validated");
    }

    #[test]
    fn collection_ids_cannot_be_launched_as_games() {
        assert!(validate_game_executable("kh-1.5-2.5", "kh-1.5-2.5", Path::new("unused")).is_err());
    }
}
