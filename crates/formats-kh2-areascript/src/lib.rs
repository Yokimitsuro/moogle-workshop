//! Compiles the KH2 scripts that say what each area has: spawns, music, events…

mod area_settings;
mod binary;
mod commands;
mod error;
mod source;
#[cfg(test)]
mod tests;
mod text;

use std::collections::BTreeMap;

pub use error::AreaScriptError;

/// The largest text of a script.
pub const MAX_AREA_SCRIPT_SOURCE_BYTES: usize = 2 * 1024 * 1024;
/// The largest compiled script.
pub const MAX_AREA_SCRIPT_BYTES: usize = 8 * 1024 * 1024;

/// A program, with its commands already compiled.
#[derive(Debug, Clone)]
struct Program {
    id: u16,
    body: Vec<u8>,
}

/// Compiles a whole script.
pub fn compile_area_script(
    source: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, AreaScriptError> {
    binary::write(&source::compile(source, cancel)?, cancel)
}

/// Replaces or adds the programs that the sources declare. If two sources have the same one,
/// the last one wins. The rest stay as they were. `original` is empty for a new file.
pub fn patch_area_script(
    original: &[u8],
    sources: &[&[u8]],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, AreaScriptError> {
    let mut programs = if original.is_empty() {
        Vec::new()
    } else {
        binary::read(original, cancel)?
    };
    let mut positions = programs
        .iter()
        .enumerate()
        .map(|(index, program)| (program.id, index))
        .collect::<BTreeMap<_, _>>();
    for source in sources {
        for program in source::compile(source, cancel)? {
            match positions.get(&program.id) {
                Some(position) => programs[*position] = program,
                None => {
                    positions.insert(program.id, programs.len());
                    programs.push(program);
                }
            }
        }
    }
    binary::write(&programs, cancel)
}
