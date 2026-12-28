//! Makes the files that say where the enemies and objects of KH2 appear.

mod error;
mod schema;
#[cfg(test)]
mod tests;
mod writer;

pub use error::SpawnPointError;

/// The largest YAML.
pub const MAX_SPAWNPOINT_YAML_BYTES: usize = 8 * 1024 * 1024;
/// The largest file for the game.
pub const MAX_SPAWNPOINT_BYTES: usize = 64 * 1024 * 1024;

/// Compiles a YAML with the groups of a file.
pub fn compile_spawnpoint(
    yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, SpawnPointError> {
    if cancel() {
        return Err(SpawnPointError::Cancelled);
    }
    if yaml.len() > MAX_SPAWNPOINT_YAML_BYTES {
        return Err(SpawnPointError::SourceTooLarge);
    }
    let groups: Vec<schema::Group> = serde_yaml_ng::from_slice(yaml)
        .map_err(|error| SpawnPointError::InvalidSource(error.to_string()))?;
    writer::Writer::new(cancel).file(&groups)
}
