//! Lists the packages of a game.

use moogle_adapter_pc::PcAdapter;
use moogle_domain::InstallationId;

use crate::Result;
use crate::arguments::InspectGame;
use crate::games::Game;

pub fn game(game: &Game, options: &InspectGame) -> Result<()> {
    let folder = &options.folder;
    let adapter = PcAdapter::open(
        game.id,
        &folder.root,
        &folder.language,
        InstallationId::new(),
        &mut |_| true,
    )?;
    println!("{} — read-only package inspection", game.name);
    println!("Observed fingerprint: {}", adapter.fingerprint());
    for pair in adapter.packages() {
        println!(
            "{}: {} indexed bundles, {} stored bytes",
            pair.path.display(),
            pair.bundles,
            pair.package_bytes
        );
    }
    if let Some(base) = &options.asset {
        let bundle = adapter.inspect_asset(base)?;
        let decoded = adapter.inspect_decoded_asset(base, &mut |_| true)?;
        println!(
            "{base}: {} decoded bytes; storage code {}; SHA-256 {}",
            decoded.decoded_bytes, decoded.storage_code, decoded.sha256
        );
        println!("{} remastered entries", bundle.sections.len());
        for section in bundle.sections {
            println!(
                "  {} — {} decoded bytes; {} stored bytes; storage code {}",
                section.name, section.decoded_size, section.stored_size, section.storage_code
            );
        }
    }
    println!("No game files changed. Inspection is not a supported-build certification.");
    Ok(())
}
