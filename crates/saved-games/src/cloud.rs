//! Steam could upload the saves of a profile over the ones of the player. This remembers in which
//! games the player has turned its cloud off.

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;

use crate::error::{At as _, SavesError};
use crate::files;
use crate::vault::Vault;

const NOTES: &str = "cloud-off.json";

impl Vault {
    /// `app` is the number of the game in Steam.
    pub fn is_cloud_off(&self, app: &str) -> Result<bool, SavesError> {
        Ok(self.without_cloud()?.contains(app))
    }

    pub fn note_cloud_off(&self, app: &str) -> Result<(), SavesError> {
        let mut apps = self.without_cloud()?;
        apps.insert(app.to_owned());
        files::write_json(&self.folder().join(NOTES), &apps)
    }

    fn without_cloud(&self) -> Result<BTreeSet<String>, SavesError> {
        let path = self.folder().join(NOTES);
        match fs::read(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(BTreeSet::new()),
            // Asking again is better than not playing.
            text => Ok(serde_json::from_slice(&text.at(&path)?).unwrap_or_default()),
        }
    }
}
