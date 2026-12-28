//! Reads and writes compiled scripts.

use crate::error::{AreaScriptError, cancelled};
use crate::{MAX_AREA_SCRIPT_BYTES, Program};
use std::collections::BTreeSet;

const TERMINATOR: [u8; 4] = [0xff, 0xff, 0, 0];

pub(crate) fn read(
    bytes: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<Program>, AreaScriptError> {
    cancelled(cancel)?;
    if bytes.len() > MAX_AREA_SCRIPT_BYTES {
        return Err(AreaScriptError::BinaryTooLarge);
    }
    if bytes.len() < TERMINATOR.len() || !bytes.len().is_multiple_of(4) {
        return Err(AreaScriptError::InvalidBinary(
            "unaligned or truncated file",
        ));
    }
    let mut programs = Vec::new();
    let mut seen = BTreeSet::new();
    let mut offset = 0_usize;
    loop {
        cancelled(cancel)?;
        if offset.checked_add(4).is_none_or(|end| end > bytes.len()) {
            return Err(AreaScriptError::InvalidBinary("missing terminator"));
        }
        let id = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        let length = usize::from(u16::from_le_bytes([bytes[offset + 2], bytes[offset + 3]]));
        if id == u16::MAX {
            if length != 0 || offset + 4 != bytes.len() {
                return Err(AreaScriptError::InvalidBinary("invalid terminator"));
            }
            break;
        }
        if length < 4 || !length.is_multiple_of(4) {
            return Err(AreaScriptError::InvalidBinary("invalid program length"));
        }
        let end = offset
            .checked_add(length)
            .ok_or(AreaScriptError::InvalidBinary("program length overflow"))?;
        if end > bytes.len() {
            return Err(AreaScriptError::InvalidBinary("truncated program"));
        }
        if !seen.insert(id) {
            return Err(AreaScriptError::InvalidBinary("duplicate program id"));
        }
        programs.push(Program {
            id,
            body: bytes[offset + 4..end].to_vec(),
        });
        offset = end;
    }
    Ok(programs)
}

pub(crate) fn write(
    programs: &[Program],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, AreaScriptError> {
    let mut size = TERMINATOR.len();
    for program in programs {
        size = size
            .checked_add(program.body.len())
            .and_then(|value| value.checked_add(4))
            .ok_or(AreaScriptError::BinaryTooLarge)?;
        if size > MAX_AREA_SCRIPT_BYTES {
            return Err(AreaScriptError::BinaryTooLarge);
        }
    }
    let mut output = Vec::with_capacity(size);
    for program in programs {
        cancelled(cancel)?;
        let length = u16::try_from(program.body.len() + 4)
            .map_err(|_| AreaScriptError::InvalidBinary("program exceeds 65535 bytes"))?;
        output.extend_from_slice(&program.id.to_le_bytes());
        output.extend_from_slice(&length.to_le_bytes());
        output.extend_from_slice(&program.body);
    }
    output.extend_from_slice(&TERMINATOR);
    Ok(output)
}
