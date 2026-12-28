//! What this version can do.

const STATUS: &str = "\
Moogle Workshop: installation validation milestone
Store discovery: Steam and Epic
Installation validation: read-only PC collection markers
KH1 adapter: experimental remastered-asset staging and transactional core
Re:Chain of Memories adapter: experimental remastered-asset staging and transactional core
KH2 adapter: experimental direct remastered-asset staging and transactional core
BBS adapter: experimental ARC and remastered-asset staging and transactional core
Dream Drop Distance adapter: experimental remastered-asset staging and transactional core
CLI commands: inspection and dry-run validation only; installation writes disabled";

pub fn print() {
    println!("{STATUS}");
}
