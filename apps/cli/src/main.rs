use clap::{Parser, Subcommand};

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
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Command::Status => {
            println!("KH Mod Manager: core contracts milestone");
            println!("Game adapters: not implemented");
            println!("Installation writes: disabled");
        }
    }
}
