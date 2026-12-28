//! The console program. It reads games, mods and profiles, and never changes the game.

mod arguments;
mod commands;
mod games;
mod output;

use clap::Parser;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() {
    if let Err(error) = commands::run(arguments::Cli::parse().command) {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}
