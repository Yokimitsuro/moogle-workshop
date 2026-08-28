use clap::{Parser, Subcommand};
use khmm_domain::HostPlatform;
use khmm_mod_package::{ModPackage, PackageLimits};
use khmm_store_steam::{DiscoveryLimits, KH_STEAM_PRODUCTS, discover_steam_auto};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "khmm", version, about = "Independent multigame KH Mod Manager")]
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
    /// Auto-discovers the three KH installations from Steam metadata.
    DiscoverSteam {
        /// Additional Steam root, library root, or steamapps directory. May be repeated.
        #[arg(long = "root")]
        roots: Vec<PathBuf>,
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
            println!("KH Mod Manager: local mod package milestone");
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
        Command::DiscoverSteam { roots } => {
            let report = discover_steam_auto(current_host(), &roots, &DiscoveryLimits::default());
            if report.installations.is_empty() {
                println!("No known Kingdom Hearts Steam products found");
                if report.searched_steamapps.is_empty() {
                    println!("No Steam library metadata found; use --root to add a location");
                }
            }
            println!("Installations: {}/3", report.installations.len());
            for product in KH_STEAM_PRODUCTS {
                if let Some(installation) = report
                    .installations
                    .iter()
                    .find(|installation| installation.product.app_id == product.app_id)
                {
                    println!(
                        "[installed] {} [{}] build {}",
                        product.display_name, product.app_id, installation.build_id
                    );
                    println!("  Root: {}", installation.root.display());
                    println!("  Games: {}", product.games.join(", "));
                } else {
                    println!("[not found] {} [{}]", product.display_name, product.app_id);
                }
            }
            for warning in &report.warnings {
                eprintln!("warning: {}: {}", warning.path.display(), warning.message);
            }
        }
    }
    Ok(())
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
