//! Settings of Panacea and LuaBackend, and the script that starts the mods.

use std::path::Path;

use super::files::{PANACEA_SETTINGS, SCRIPT_DIR, normalized_panacea_path};
use crate::error::{Error, Result};
use crate::games::{BBS_GAME, DDD_GAME, KH1_GAME, KH2_GAME, RECOM_GAME};
use crate::io;

pub(super) fn supported_game(game: &str) -> Result<&'static str> {
    match game {
        KH1_GAME => Ok(KH1_GAME),
        RECOM_GAME => Ok(RECOM_GAME),
        KH2_GAME => Ok(KH2_GAME),
        BBS_GAME => Ok(BBS_GAME),
        DDD_GAME => Ok(DDD_GAME),
        _ => Err(Error::Unsupported(format!(
            "LuaBackend is not configured for {game}"
        ))),
    }
}

pub(super) fn runtime_game(game: &str) -> Result<&'static str> {
    match supported_game(game)? {
        KH1_GAME => Ok("kh1"),
        RECOM_GAME => Ok("recom"),
        KH2_GAME => Ok("kh2"),
        BBS_GAME => Ok("bbs"),
        DDD_GAME => Ok("kh3d"),
        _ => unreachable!("supported_game returns only known games"),
    }
}

pub(super) fn panacea_configuration_for(root: &Path, mod_root: &Path) -> Result<Vec<u8>> {
    let root = io::root(root)?;
    let settings = io::file(&root, Path::new(PANACEA_SETTINGS))?;
    let metadata = std::fs::metadata(&settings)?;
    if metadata.len() == 0 || metadata.len() > 64 * 1024 {
        return Err(Error::Invalid("Panacea settings size limit"));
    }
    let text = std::fs::read_to_string(settings)
        .map_err(|_| Error::Invalid("Panacea settings must be UTF-8 text"))?;
    let path = normalized_panacea_path(mod_root)?;
    let mut replacements = 0_usize;
    let mut output = String::with_capacity(text.len().saturating_add(path.len()));
    for line in text.split_inclusive('\n') {
        let ending = if line.ends_with("\r\n") {
            "\r\n"
        } else if line.ends_with('\n') {
            "\n"
        } else {
            ""
        };
        let body = line.strip_suffix(ending).unwrap_or(line);
        if body
            .split_once('=')
            .is_some_and(|(key, _)| key.trim() == "mod_path")
        {
            replacements += 1;
            output.push_str("mod_path=");
            output.push_str(path);
            output.push_str(ending);
        } else {
            output.push_str(line);
        }
    }
    if replacements != 1 {
        return Err(Error::Runtime(
            "Panacea settings must contain exactly one mod_path entry before profile data can be activated."
                .into(),
        ));
    }
    Ok(output.into_bytes())
}

pub(super) fn new_panacea_configuration_for(mod_root: &Path) -> Result<Vec<u8>> {
    let path = normalized_panacea_path(mod_root)?;
    Ok(format!(
        "# Managed by Moogle Workshop. Restored by its transaction journal.\nmod_path={path}\n"
    )
    .into_bytes())
}

pub(super) fn configuration(root: &Path, game: &str) -> Result<String> {
    let selected = runtime_game(game)?;
    let root = io::root(root)?;
    let path = root.join(SCRIPT_DIR);
    let path = path
        .to_str()
        .ok_or(Error::Invalid("non-Unicode script path"))?;
    let path = path.strip_prefix("\\\\?\\").unwrap_or(path);
    let script_path = toml::Value::String(path.into()).to_string();
    let mut text =
        String::from("# Managed by Moogle Workshop. Restored by its transaction journal.\n");
    for (key, exe, docs) in [
        (
            "kh1",
            "KINGDOM HEARTS FINAL MIX.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX",
        ),
        (
            "kh2",
            "KINGDOM HEARTS II FINAL MIX.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX",
        ),
        (
            "recom",
            "KINGDOM HEARTS Re_Chain of Memories.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX",
        ),
        (
            "bbs",
            "KINGDOM HEARTS Birth by Sleep FINAL MIX.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX",
        ),
        (
            "kh3d",
            "KINGDOM HEARTS Dream Drop Distance.exe",
            "KINGDOM HEARTS HD 2.8 Final Chapter Prologue",
        ),
    ] {
        text.push_str(&format!(
            "\n[{key}]\nexe = \"{exe}\"\ngame_docs = \"{docs}\"\n"
        ));
        if key == selected {
            text.push_str(&format!(
                "scripts = [{{ path = {script_path}, relative = false }}]\n"
            ));
        } else {
            text.push_str("scripts = []\n");
        }
    }
    Ok(text)
}

pub(super) fn literal(text: &str) -> String {
    let mut equals = String::new();
    while text.contains(&format!("]{equals}]")) {
        equals.push('=');
    }
    // Initial newline is deliberately discarded by Lua's long-string grammar.
    format!("[{equals}[\n{text}]{equals}]")
}

pub(super) fn dispatcher(sources: &[(String, String)]) -> String {
    let mut lua = String::from(
        "-- Moogle Workshop profile: low priority first, high priority last.\nlocal host = _G\nlocal scripts = {}\nlocal stopped = false\nlocal function stop(name, reason)\n  stopped = true\n  ConsolePrint('Moogle Workshop: Lua profile stopped: '..name..': '..tostring(reason)..'. Restart the game before retrying.', 3)\nend\nlocal function call(script, name)\n  local fn = rawget(script.env, name)\n  if type(fn) == 'function' then\n    local ok, err = pcall(fn)\n    if not ok then stop(script.name, err) end\n  end\nend\n",
    );
    for (name, source) in sources {
        lua.push_str(&format!(
            "scripts[#scripts+1] = {{ name = {}, source = {} }}\n",
            literal(name),
            literal(source)
        ));
    }
    lua.push_str("function _OnInit()\n  for _, script in ipairs(scripts) do\n    local env = setmetatable({ LUA_NAME = script.name }, { __index = host })\n    env._G = env\n    script.env = env\n    local fn, err = load(script.source, '@'..script.name, 't', env)\n    if not fn then stop(script.name, err); return end\n    local ok, reason = pcall(fn)\n    if not ok then stop(script.name, reason); return end\n    call(script, '_OnInit')\n    if stopped then return end\n  end\nend\nfunction _OnFrame()\n  if stopped then return end\n  for _, script in ipairs(scripts) do\n    call(script, '_OnFrame')\n    if stopped then return end\n  end\nend\n");
    lua
}
