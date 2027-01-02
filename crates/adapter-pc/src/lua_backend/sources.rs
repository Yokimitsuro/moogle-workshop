//! Reads the scripts, their modules and the plugins of the mods.

use moogle_adapter_api::{ContentProvider, Observer};
use moogle_domain::{ContentRef, Digest};
use moogle_formats_pe::{DEFAULT_MAX_PE_OFFSET, Machine, PeKind, inspect_pe};
use sha2::{Digest as _, Sha256};
use std::io::{Cursor, Write};

use super::inputs::{
    MAX_PLUGIN_BYTES, MAX_TOTAL_PLUGIN_BYTES, MAX_TOTAL_SOURCE, Module, ModuleKind, Plugin, Script,
};
use super::plugin_file::PluginFile;
use crate::error::{Error, Result};
use crate::progress::check;

/// Returns the name and the text of each script. All of them must be valid Lua.
pub(super) fn read_scripts(
    scripts: &[Script],
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<Vec<(String, String)>> {
    let mut sources = Vec::with_capacity(scripts.len());
    let mut total = 0;
    for (index, script) in scripts.iter().enumerate() {
        check(
            observer,
            "preparing-lua",
            index as u64,
            scripts.len() as u64,
        )?;
        total += script.content.size;
        if script.content.size > moogle_lua_runtime::MAX_SOURCE_BYTES as u64
            || total > MAX_TOTAL_SOURCE
        {
            return Err(Error::Invalid("Lua source limit"));
        }
        let bytes = read_content(content, &script.content)?;
        check_lua(&script.target, &bytes)?;
        let source =
            String::from_utf8(bytes).map_err(|_| Error::Invalid("Lua must be UTF-8 source"))?;
        sources.push((script.target.clone(), source));
    }
    Ok(sources)
}

/// Reads the modules of the scripts, and checks that each one is what its name says.
pub(super) fn prepare_modules(
    modules: &[Module],
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<Vec<(String, Vec<u8>)>> {
    let mut prepared = Vec::with_capacity(modules.len());
    let mut total = 0_u64;
    for (index, module) in modules.iter().enumerate() {
        check(
            observer,
            "preparing-lua",
            index as u64,
            modules.len() as u64,
        )?;
        total = total.saturating_add(module.content.size);
        if module.content.size > MAX_PLUGIN_BYTES || total > MAX_TOTAL_PLUGIN_BYTES {
            return Err(Error::Invalid("Lua module size limit"));
        }
        let bytes = read_content(content, &module.content)?;
        match module.kind {
            ModuleKind::Dll => check_dll(&module.target, &bytes)?,
            ModuleKind::Lua => check_lua(&module.target, &bytes)?,
            ModuleKind::Text => {}
        }
        prepared.push((module.destination.clone(), bytes));
    }
    Ok(prepared)
}

/// Reads the plugins, and checks that each DLL is for this system. It does not load them.
pub(crate) fn prepare_plugins(
    plugins: &[Plugin],
    content: &dyn ContentProvider,
    observer: &mut Observer<'_>,
) -> Result<Vec<(String, Vec<u8>)>> {
    let mut prepared = Vec::with_capacity(plugins.len());
    let mut total = 0_u64;
    for (index, plugin) in plugins.iter().enumerate() {
        check(
            observer,
            "preparing-native-plugins",
            index as u64,
            plugins.len() as u64,
        )?;
        total = total.saturating_add(plugin.content.size);
        if plugin.content.size == 0
            || plugin.content.size > MAX_PLUGIN_BYTES
            || total > MAX_TOTAL_PLUGIN_BYTES
        {
            return Err(Error::Invalid("native plugin size limit"));
        }
        let bytes = read_content(content, &plugin.content)?;
        if plugin.kind == PluginFile::Code {
            check_dll(&plugin.target, &bytes)?;
        }
        prepared.push((plugin.destination.clone(), bytes));
    }
    Ok(prepared)
}

fn check_lua(target: &str, bytes: &[u8]) -> Result<()> {
    moogle_lua_runtime::validate_source(bytes)
        .map_err(|error| Error::Executable(format!("{target}: {error}")))
}

fn check_dll(target: &str, bytes: &[u8]) -> Result<()> {
    let header = inspect_pe(&mut Cursor::new(bytes), DEFAULT_MAX_PE_OFFSET)
        .map_err(|error| Error::Executable(format!("{target} is not a valid PE file: {error}")))?;
    if header.machine != Machine::Amd64 || header.kind != PeKind::Pe32Plus || !header.is_dll() {
        return Err(Error::Executable(format!(
            "{target} is not an AMD64 Windows DLL"
        )));
    }
    Ok(())
}

/// Reads a file of a mod. It must be exactly the expected one.
fn read_content(content: &dyn ContentProvider, source: &ContentRef) -> Result<Vec<u8>> {
    let mut output = Limited {
        bytes: Vec::new(),
        limit: source.size as usize,
    };
    content.copy_to(source, &mut output)?;
    if output.bytes.len() != output.limit
        || Digest::new(Sha256::digest(&output.bytes).into()) != source.digest
    {
        return Err(Error::Changed);
    }
    Ok(output.bytes)
}

struct Limited {
    bytes: Vec<u8>,
    limit: usize,
}

impl Write for Limited {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.bytes.len().saturating_add(bytes.len()) > self.limit {
            return Err(std::io::Error::other("Lua content size exceeded"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
