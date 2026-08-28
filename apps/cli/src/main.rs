use clap::{Parser, Subcommand};
use khmm_mod_package::{ModPackage, PackageLimits};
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
    }
    Ok(())
}
