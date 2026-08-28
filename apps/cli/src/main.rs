use clap::{Parser, Subcommand};
use khmm_domain::HostPlatform;
use khmm_mod_package::{ModPackage, PackageLimits};
use khmm_store_steam::{DiscoveryLimits, discover_steam};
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
    /// Discovers known KH products below explicitly supplied Steam roots.
    DiscoverSteam {
        /// Steam root, library root, or steamapps directory. May be repeated.
        #[arg(long = "root", required = true)]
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
            let report = discover_steam(current_host(), &roots, &DiscoveryLimits::default());
            if report.installations.is_empty() {
                println!("No known Kingdom Hearts Steam products found");
            }
            for installation in &report.installations {
                println!(
                    "{} [{}] build {}",
                    installation.product.display_name,
                    installation.product.app_id,
                    installation.build_id
                );
                println!("  Root: {}", installation.root.display());
                println!("  Games: {}", installation.product.games.join(", "));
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
