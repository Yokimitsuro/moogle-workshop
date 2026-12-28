//! Writes every theme picture to a folder, to review crops against real games.
//! `cargo run -p moogle-theme-art --example export -- <folder> [--steam <folder>] [installation]...`
use std::path::PathBuf;

fn main() {
    let mut arguments = std::env::args().skip(1);
    let output = PathBuf::from(arguments.next().expect("output folder"));
    let (mut installations, mut steam) = (Vec::new(), Vec::new());
    while let Some(argument) = arguments.next() {
        if argument == "--steam" {
            steam.push(PathBuf::from(arguments.next().expect("Steam folder")));
        } else {
            installations.push(PathBuf::from(argument));
        }
    }
    for entry in moogle_theme_art::THEME_ART {
        match moogle_theme_art::load(entry.theme, &output, &installations, &steam) {
            Ok(art) => println!("{}: {} bytes, {}", entry.theme, art.bytes.len(), art.mime),
            Err(error) => println!("{}: {error}", entry.theme),
        }
    }
}
