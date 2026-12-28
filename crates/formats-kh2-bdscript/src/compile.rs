//! From the text of a script to its program.

use crate::emit::emit;
use crate::error::{BdScriptError, check_cancel};
use crate::layout::layout;
use crate::parser::{ParserState, split_document};

/// Compiles a script. `load_include` gives the files that it includes, with their path next to
/// the file that names them.
pub fn compile_bdscript<Loader, Cancel>(
    main_path: &str,
    source: &[u8],
    mut load_include: Loader,
    cancel: &Cancel,
) -> Result<Vec<u8>, BdScriptError>
where
    Loader: FnMut(&str) -> Result<Vec<u8>, String>,
    Cancel: Fn() -> bool,
{
    check_cancel(cancel)?;
    let (header, body) = split_document(source)?;
    if header.is_empty && body.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut parser = ParserState {
        loader: &mut load_include,
        cancel,
        statements: Vec::new(),
        stack: Vec::new(),
        total_bytes: source.len(),
        file_count: 0,
    };
    parser.parse_file(main_path, &body)?;
    let layout = layout(&header, &parser.statements)?;
    emit(&header, &parser.statements, &layout, cancel)
}
