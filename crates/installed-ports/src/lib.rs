//! Finds the games that have their own Windows installer. It does not change anything.

#[cfg(windows)]
mod registry;

use moogle_product_catalog::{KH_PRODUCTS, KhProduct};
use std::path::PathBuf;

/// A game that its own installer put on the computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortInstallation {
    pub product: &'static KhProduct,
    pub root: PathBuf,
    pub version: String,
}

/// What Windows knows about an installed program.
struct Program {
    folder: PathBuf,
    version: String,
}

/// The installed ports. Only Windows keeps a list of the installed programs.
#[must_use]
pub fn discover_ports() -> Vec<PortInstallation> {
    #[cfg(windows)]
    {
        ports(registry::program)
    }
    #[cfg(not(windows))]
    {
        ports(|_| None)
    }
}

fn ports(find: impl Fn(&str) -> Option<Program>) -> Vec<PortInstallation> {
    let installed = KH_PRODUCTS.iter().filter_map(|product| {
        let program = find(product.uninstall_key?)?;
        // The folder is still listed if somebody deleted it by hand.
        let root = program.folder.canonicalize().ok()?;
        (program.folder.is_absolute() && root.is_dir()).then(|| PortInstallation {
            product,
            root,
            version: short_version(&program.version),
        })
    });
    installed.collect()
}

/// `0.1.5+072150b4` is shown as `0.1.5`.
fn short_version(version: &str) -> String {
    let number = version.split('+').next().unwrap_or_default().trim();
    number.chars().take(32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_ports_whose_folder_exists() {
        let game = tempfile::tempdir().unwrap();
        let days = KH_PRODUCTS.iter().find(|one| one.id == "kh-days-port");
        let key = days.unwrap().uninstall_key.unwrap();
        let found = ports(|asked| {
            let folder = if asked == key {
                game.path().to_owned()
            } else {
                game.path().join("deleted")
            };
            let version = "0.1.5+072150b4".to_owned();
            Some(Program { folder, version })
        });
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].product.id, "kh-days-port");
        assert_eq!(found[0].root, game.path().canonicalize().unwrap());
        assert_eq!(found[0].version, "0.1.5");
        assert!(ports(|_| None).is_empty());
    }

    #[test]
    fn a_relative_folder_is_ignored() {
        let found = ports(|_| {
            Some(Program {
                folder: PathBuf::from("."),
                version: String::new(),
            })
        });
        assert!(found.is_empty());
    }
}
