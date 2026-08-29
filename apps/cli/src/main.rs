use clap::{Parser, Subcommand};
use moogle_domain::HostPlatform;
use moogle_installation_pc::{CandidateState, ValidationReport, validate_product_root};
use moogle_mod_package::{ModPackage, PackageLimits};
use moogle_product_catalog::KH_PRODUCTS;
use moogle_store_epic::{DiscoveryLimits as EpicLimits, discover_epic_auto};
use moogle_store_steam::{DiscoveryLimits as SteamLimits, discover_steam_auto};
use std::path::{Path, PathBuf};

#[derive(Debug, Parser)]
#[command(
    name = "moogle-workshop",
    version,
    about = "Moogle Workshop: independent multigame KH Mod Manager"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Prints the current private-development milestone.
    Status,
    /// Inspects manifest metadata without extracting or hashing package content.
    Inspect {
        /// Local .khmod package.
        package: PathBuf,
    },
    /// Streams and verifies all content declared by a local .khmod package.
    Verify {
        /// Local .khmod package.
        package: PathBuf,
    },
    /// Auto-discovers the three KH installations across supported stores.
    Discover {
        /// Additional Steam root or library. May be repeated.
        #[arg(long = "steam-root")]
        steam_roots: Vec<PathBuf>,
        /// Additional Epic LauncherInstalled.dat file. May be repeated.
        #[arg(long = "epic-manifest")]
        epic_manifests: Vec<PathBuf>,
    },
    /// Auto-discovers the three KH installations from Steam metadata.
    DiscoverSteam {
        /// Additional Steam root, library root, or steamapps directory. May be repeated.
        #[arg(long = "root")]
        roots: Vec<PathBuf>,
    },
    /// Validates a manually selected product root without store metadata or writes.
    ValidateInstallation {
        /// Stable product ID: kh-1.5-2.5, kh-2.8, or kh3.
        #[arg(long)]
        product: String,
        /// Existing product installation directory.
        #[arg(long)]
        root: PathBuf,
    },
}

fn main() {
    if let Err(error) = run(Cli::parse()) {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    match cli.command {
        Command::Status => {
            println!("Moogle Workshop: installation validation milestone");
            println!("Store discovery: Steam and Epic");
            println!("Installation validation: read-only PC collection markers");
            println!("Game adapters: not implemented");
            println!("Installation writes: disabled");
        }
        Command::Inspect { package } => {
            let package = ModPackage::open(package, &PackageLimits::default())?;
            let manifest = package.manifest();
            println!("{} {}", manifest.id, manifest.version);
            println!("Name: {}", manifest.name);
            println!("Authors: {}", manifest.authors.join(", "));
            println!("Variants: {}", manifest.variants.len());
            for variant in &manifest.variants {
                println!(
                    "- {}: {} game(s), {} operation(s)",
                    variant.id,
                    variant.games.len(),
                    variant.operations.len()
                );
            }
        }
        Command::Verify { package } => {
            let package = ModPackage::open(package, &PackageLimits::default())?;
            package.verify_all()?;
            println!(
                "Verified {} {} ({})",
                package.manifest().id,
                package.manifest().version,
                package.path().display()
            );
        }
        Command::Discover {
            steam_roots,
            epic_manifests,
        } => {
            let host = current_host();
            let steam = discover_steam_auto(host.clone(), &steam_roots, &SteamLimits::default());
            let epic = discover_epic_auto(host, &epic_manifests, &EpicLimits::default());
            let found = KH_PRODUCTS
                .iter()
                .filter(|product| {
                    steam
                        .installations
                        .iter()
                        .any(|installation| installation.product.id == product.id)
                        || epic
                            .installations
                            .iter()
                            .any(|installation| installation.product.id == product.id)
                })
                .count();
            println!("Installations: {found}/3");
            for product in KH_PRODUCTS {
                println!("{}", product.display_name);
                let steam_installation = steam
                    .installations
                    .iter()
                    .find(|installation| installation.product.id == product.id);
                let epic_installation = epic
                    .installations
                    .iter()
                    .find(|installation| installation.product.id == product.id);
                if let Some(installation) = steam_installation {
                    println!(
                        "  [Steam] build {} — {}",
                        installation.build_id,
                        display_path(&installation.root)
                    );
                    print_discovered_validation(product.id, &installation.root);
                }
                if let Some(installation) = epic_installation {
                    println!(
                        "  [Epic] version {} — {}",
                        installation.app_version,
                        display_path(&installation.root)
                    );
                    print_discovered_validation(product.id, &installation.root);
                }
                if steam_installation.is_none() && epic_installation.is_none() {
                    println!("  [not found]");
                }
            }
            for warning in &steam.warnings {
                eprintln!(
                    "warning [Steam]: {}: {}",
                    warning.path.display(),
                    warning.message
                );
            }
            for warning in &epic.warnings {
                eprintln!(
                    "warning [Epic]: {}: {}",
                    warning.path.display(),
                    warning.message
                );
            }
        }
        Command::DiscoverSteam { roots } => {
            let report = discover_steam_auto(current_host(), &roots, &SteamLimits::default());
            if report.installations.is_empty() {
                println!("No known Kingdom Hearts Steam products found");
                if report.searched_steamapps.is_empty() {
                    println!("No Steam library metadata found; use --root to add a location");
                }
            }
            println!("Installations: {}/3", report.installations.len());
            for product in KH_PRODUCTS {
                if let Some(installation) = report
                    .installations
                    .iter()
                    .find(|installation| installation.product.steam_app_id == product.steam_app_id)
                {
                    println!(
                        "[installed] {} [{}] build {}",
                        product.display_name, product.steam_app_id, installation.build_id
                    );
                    println!("  Root: {}", display_path(&installation.root));
                    println!("  Games: {}", product.games.join(", "));
                } else {
                    println!(
                        "[not found] {} [{}]",
                        product.display_name, product.steam_app_id
                    );
                }
            }
            for warning in &report.warnings {
                eprintln!("warning: {}: {}", warning.path.display(), warning.message);
            }
        }
        Command::ValidateInstallation { product, root } => {
            let report = validate_product_root(&product, &root)?;
            println!("Product: {}", report.product.display_name);
            println!("Root: {}", display_path(&report.root));
            print_validation_report(&report, "");
            if !report.is_valid() {
                return Err(std::io::Error::other(format!(
                    "{} is not a validated {} installation",
                    display_path(&report.root),
                    report.product.id
                ))
                .into());
            }
        }
    }
    Ok(())
}

fn print_discovered_validation(product_id: &str, root: &Path) {
    match validate_product_root(product_id, root) {
        Ok(report) => print_validation_report(&report, "    "),
        Err(error) => println!("    [metadata only] executable check failed: {error}"),
    }
}

fn print_validation_report(report: &ValidationReport, indent: &str) {
    if let Some(candidate) = report.matched() {
        println!("{indent}[validated] {}", display_path(&candidate.path));
        return;
    }
    println!("{indent}[not validated] no accepted collection executable");
    for candidate in &report.candidates {
        match &candidate.state {
            CandidateState::Missing => println!(
                "{indent}  missing: {}",
                candidate.relative_path.as_path().display()
            ),
            CandidateState::Rejected(reason) => println!(
                "{indent}  rejected: {} ({reason})",
                candidate.relative_path.as_path().display()
            ),
            CandidateState::Matched(_) => {}
        }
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
