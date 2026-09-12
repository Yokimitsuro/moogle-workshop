//! Optional LuaBackend Hook integration. Native scripts are explicitly trusted
//! and are not executed in our restricted worker. A structurally validated existing
//! Panacea/LuaBackend pair can be reused without replacing its runtime binaries.
use super::*;
use moogle_formats_pe::{DEFAULT_MAX_PE_OFFSET, Machine, PeKind, inspect_pe};
use std::io::{Cursor, Read};

pub const VERSION: &str = "v1.9.1-hook";
pub const DOWNLOAD: &str =
    "https://github.com/Sirius902/LuaBackend/releases/download/v1.9.1-hook/DBGHELP.zip";
pub const ARCHIVE_SHA256: &str = "61889ff6f7af080d9f65db8c5ded8e3521311999aaa23e2b62d9cf172d818fd0";
pub const ARCHIVE_SIZE: usize = 440843;
pub const SCRIPT_DIR: &str = ".moogle-lua-kh1";
pub const OWNED_FILES: [&str; 3] = [
    "DBGHELP.dll",
    "LuaBackend.toml",
    ".moogle-lua-kh1/profile.lua",
];
const PANACEA_SETTINGS: &str = "panacea_settings.txt";
const PANACEA_RUNTIME: &str = "DBGHELP.dll";
const PANACEA_LUA_BACKEND: &str = "LuaBackend.dll";
const MAX_SCRIPTS: usize = 128;
const MAX_TOTAL_SOURCE: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Script {
    pub target: String,
    pub content: ContentRef,
}

/// Every operation has exactly one destination: container adapter or Lua host.
/// Same-path conflicts keep the last winner, preserving low-to-high precedence.
pub fn partition(plan: &PatchPlan) -> Result<(PatchPlan, Vec<Script>)> {
    let mut assets = Vec::new();
    let mut scripts = BTreeMap::new();
    for (order, operation) in plan.operations().iter().enumerate() {
        let AssetTarget::Path(path) = &operation.target else {
            assets.push(operation.clone());
            continue;
        };
        let lower = path.as_str().to_ascii_lowercase();
        if !lower.starts_with("scripts/") {
            assets.push(operation.clone());
            continue;
        }
        let filename = &lower[8..];
        let (PatchAction::Replace(content) | PatchAction::Add(content)) = &operation.action else {
            return Err(Error::Unsupported(path.to_string()));
        };
        if filename.is_empty()
            || filename.contains('/')
            || !filename.ends_with(".lua")
            || content.size == 0
            || content.size > moogle_lua_runtime::MAX_SOURCE_BYTES as u64
        {
            return Err(Error::Unsupported(path.to_string()));
        }
        scripts.insert(
            lower,
            (
                order,
                Script {
                    target: path.to_string(),
                    content: content.clone(),
                },
            ),
        );
    }
    let mut ordered: Vec<_> = scripts.into_values().collect();
    ordered.sort_by_key(|(order, _)| *order);
    let scripts: Vec<_> = ordered.into_iter().map(|(_, script)| script).collect();
    if scripts.len() > MAX_SCRIPTS
        || scripts.iter().map(|s| s.content.size).sum::<u64>() > MAX_TOTAL_SOURCE
    {
        return Err(Error::Invalid("Lua profile exceeds script limits"));
    }
    Ok((
        PatchPlan::new(plan.installation(), assets)
            .map_err(|_| Error::Invalid("asset plan size"))?,
        scripts,
    ))
}

/// Exact originals reviewed before consent. Managed replacements retain their
/// journaled originals across profile switches, rather than adopting our DLL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoaderState {
    originals: Vec<(String, Option<Digest>)>,
    runtime: RuntimeState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RuntimeState {
    Standalone,
    ExistingPanacea(Vec<(String, Digest)>),
}
impl LoaderState {
    pub fn originals(&self) -> &[(String, Option<Digest>)] {
        &self.originals
    }
    pub fn replacement_files(&self) -> Vec<String> {
        self.originals
            .iter()
            .filter(|(_, digest)| digest.is_some())
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn reuses_existing_runtime(&self) -> bool {
        matches!(self.runtime, RuntimeState::ExistingPanacea(_))
    }

    pub fn runtime_identity(&self) -> &[(String, Digest)] {
        match &self.runtime {
            RuntimeState::Standalone => &[],
            RuntimeState::ExistingPanacea(identity) => identity,
        }
    }
}

fn present(root: &Path, name: &str) -> Result<bool> {
    match std::fs::symlink_metadata(root.join(name)) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn validated_amd64_dll(root: &Path, name: &str, observer: &mut Observer<'_>) -> Result<Digest> {
    let path = io::file(root, Path::new(name))?;
    if std::fs::metadata(&path)?.len() > 64 * 1024 * 1024 {
        return Err(Error::Invalid("existing runtime DLL exceeds size limit"));
    }
    let header = inspect_pe(&mut File::open(&path)?, DEFAULT_MAX_PE_OFFSET)
        .map_err(|error| Error::Runtime(format!("Invalid {name}: {error}")))?;
    if header.machine != Machine::Amd64 || header.kind != PeKind::Pe32Plus || !header.is_dll() {
        return Err(Error::Runtime(format!(
            "{name} is not an AMD64 Windows DLL"
        )));
    }
    io::hash(&path, observer)
}

fn runtime_state(root: &Path, observer: &mut Observer<'_>) -> Result<RuntimeState> {
    let settings = present(root, PANACEA_SETTINGS)?;
    let lua_backend = present(root, PANACEA_LUA_BACKEND)?;
    if !settings && !lua_backend {
        return Ok(RuntimeState::Standalone);
    }
    if !settings || !lua_backend || !present(root, PANACEA_RUNTIME)? {
        return Err(Error::Runtime(
            "An incomplete Panacea/LuaBackend installation is present. Repair or remove it with its original installer before playing."
                .into(),
        ));
    }
    let settings_path = io::file(root, Path::new(PANACEA_SETTINGS))?;
    let settings_length = std::fs::metadata(&settings_path)?.len();
    if settings_length == 0 || settings_length > 64 * 1024 {
        return Err(Error::Invalid("Panacea settings size limit"));
    }
    let settings_text = std::fs::read_to_string(&settings_path)
        .map_err(|_| Error::Invalid("Panacea settings must be UTF-8 text"))?;
    if !settings_text.lines().any(|line| {
        line.split_once('=')
            .is_some_and(|(key, value)| key.trim() == "mod_path" && !value.trim().is_empty())
    }) {
        return Err(Error::Runtime(
            "Panacea settings do not declare a mod_path. Repair the existing installation before playing."
                .into(),
        ));
    }
    let identity = vec![
        (
            PANACEA_RUNTIME.into(),
            validated_amd64_dll(root, PANACEA_RUNTIME, observer)?,
        ),
        (
            PANACEA_LUA_BACKEND.into(),
            validated_amd64_dll(root, PANACEA_LUA_BACKEND, observer)?,
        ),
        (PANACEA_SETTINGS.into(), io::hash(&settings_path, observer)?),
    ];
    Ok(RuntimeState::ExistingPanacea(identity))
}

/// Inspection only: existing runtime/configuration can be backed up after
/// explicit consent. Other loader types and unmanaged script files still block.
/// `managed` must come from a verified committed transaction, never the renderer.
pub fn inspect_installation(
    root: &Path,
    managed: &[(String, Option<Digest>)],
    observer: &mut Observer<'_>,
) -> Result<LoaderState> {
    let root = io::root(root)?;
    let owned = |name: &str| {
        managed
            .iter()
            .find(|(p, _)| p.replace('\\', "/").eq_ignore_ascii_case(name))
    };
    for name in ["DINPUT8.dll", "lua54.dll"] {
        match std::fs::symlink_metadata(root.join(name)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
            Ok(_) => {
                io::file(&root, Path::new(name))?;
                return Err(Error::Runtime(format!(
                    "Another loader is present: {name}. Automatic replacement supports DBGHELP.dll and LuaBackend.toml only. Remove this other loader with its original installer first."
                )));
            }
        }
    }
    let runtime = runtime_state(&root, observer)?;
    let directory = root.join(SCRIPT_DIR);
    match std::fs::symlink_metadata(&directory) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
        Ok(_) => {
            io::root(&directory)?;
            for entry in std::fs::read_dir(&directory)? {
                let entry = entry?;
                let relative = format!("{SCRIPT_DIR}/{}", entry.file_name().to_string_lossy());
                io::file(&root, Path::new(&relative))?;
                if !OWNED_FILES.contains(&relative.as_str()) || owned(&relative).is_none() {
                    return Err(Error::Invalid(
                        "unmanaged files in the profile script directory",
                    ));
                }
            }
        }
    }
    let mut originals = Vec::new();
    let owned_runtime_files: &[&str] = if matches!(&runtime, RuntimeState::ExistingPanacea(_)) {
        &["LuaBackend.toml"]
    } else {
        &["DBGHELP.dll", "LuaBackend.toml"]
    };
    for name in owned_runtime_files {
        let digest = if let Some((_, original)) = owned(name) {
            *original
        } else {
            match std::fs::symlink_metadata(root.join(name)) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(e.into()),
                Ok(meta) => {
                    if meta.len() > 64 * 1024 * 1024 {
                        return Err(Error::Invalid("existing loader exceeds backup size limit"));
                    }
                    Some(io::hash(&io::file(&root, Path::new(name))?, observer)?)
                }
            }
        };
        originals.push(((*name).to_owned(), digest));
    }
    Ok(LoaderState { originals, runtime })
}

/// Private fields prevent callers from staging arbitrary native files.
pub struct BackendFiles {
    game: &'static str,
    dll: Option<Vec<u8>>,
    config: Vec<u8>,
    dispatcher: Vec<u8>,
}
impl BackendFiles {
    #[cfg(test)]
    pub(super) fn synthetic(root: &Path) -> Self {
        Self::synthetic_for(root, GAME)
    }

    #[cfg(test)]
    pub(super) fn synthetic_for(root: &Path, game: &str) -> Self {
        let game = supported_game(game).unwrap();
        Self {
            game,
            dll: Some(b"synthetic fixture, never executed".to_vec()),
            config: configuration(root, game).unwrap().into_bytes(),
            dispatcher: dispatcher(&[("fixture.lua".into(), "function _OnFrame() end".into())])
                .into_bytes(),
        }
    }

    #[cfg(test)]
    pub(super) fn synthetic_existing(root: &Path) -> Self {
        let mut files = Self::synthetic(root);
        files.dll = None;
        files
    }

    pub fn prepare(
        archive: &[u8],
        root: &Path,
        game: &str,
        scripts: &[Script],
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        let dll = decode_archive(archive)?;
        Self::prepare_sources(Some(dll), root, game, scripts, content, observer)
    }

    pub fn prepare_existing(
        root: &Path,
        game: &str,
        scripts: &[Script],
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        Self::prepare_sources(None, root, game, scripts, content, observer)
    }

    fn prepare_sources(
        dll: Option<Vec<u8>>,
        root: &Path,
        game: &str,
        scripts: &[Script],
        content: &dyn ContentProvider,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        let game = supported_game(game)?;
        if scripts.is_empty() || scripts.len() > MAX_SCRIPTS {
            return Err(Error::Invalid("empty or oversized Lua profile"));
        }
        let mut sources = Vec::new();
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
            let mut bytes = SourceBytes {
                bytes: Vec::new(),
                limit: script.content.size as usize,
            };
            content.copy_to(&script.content, &mut bytes)?;
            if bytes.bytes.len() != bytes.limit
                || Digest::new(Sha256::digest(&bytes.bytes).into()) != script.content.digest
            {
                return Err(Error::Changed);
            }
            moogle_lua_runtime::validate_source(&bytes.bytes)
                .map_err(|e| Error::Executable(format!("{}: {e}", script.target)))?;
            let source = String::from_utf8(bytes.bytes)
                .map_err(|_| Error::Invalid("Lua must be UTF-8 source"))?;
            sources.push((script.target.clone(), source));
        }
        Ok(Self {
            game,
            dll,
            config: configuration(root, game)?.into_bytes(),
            dispatcher: dispatcher(&sources).into_bytes(),
        })
    }
}

fn decode_archive(archive: &[u8]) -> Result<Vec<u8>> {
    if archive.len() != ARCHIVE_SIZE || format!("{:x}", Sha256::digest(archive)) != ARCHIVE_SHA256 {
        return Err(Error::Invalid("LuaBackend download hash mismatch"));
    }
    let mut zip =
        zip::ZipArchive::new(Cursor::new(archive)).map_err(|e| Error::Executable(e.to_string()))?;
    if zip.len() != 2 {
        return Err(Error::Invalid("LuaBackend archive layout"));
    }
    let mut entry = zip
        .by_name("DBGHELP.dll")
        .map_err(|e| Error::Executable(e.to_string()))?;
    if entry.size() != 935424 {
        return Err(Error::Invalid("LuaBackend DLL size"));
    }
    let mut dll = Vec::new();
    (&mut entry).take(935425).read_to_end(&mut dll)?;
    if dll.len() != 935424 || !dll.starts_with(b"MZ") {
        return Err(Error::Invalid("LuaBackend DLL content"));
    }
    Ok(dll)
}

fn supported_game(game: &str) -> Result<&'static str> {
    match game {
        GAME => Ok(GAME),
        KH2_GAME => Ok(KH2_GAME),
        BBS_GAME => Ok(BBS_GAME),
        _ => Err(Error::Unsupported(format!(
            "LuaBackend is not configured for {game}"
        ))),
    }
}

fn configuration(root: &Path, game: &str) -> Result<String> {
    let selected = match supported_game(game)? {
        GAME => "kh1",
        KH2_GAME => "kh2",
        BBS_GAME => "bbs",
        _ => unreachable!("supported_game returns only known games"),
    };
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

fn literal(text: &str) -> String {
    let mut equals = String::new();
    while text.contains(&format!("]{equals}]")) {
        equals.push('=');
    }
    // Initial newline is deliberately discarded by Lua's long-string grammar.
    format!("[{equals}[\n{text}]{equals}]")
}

fn dispatcher(sources: &[(String, String)]) -> String {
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

struct SourceBytes {
    bytes: Vec<u8>,
    limit: usize,
}
impl Write for SourceBytes {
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

impl PreparedPcHdBuild {
    /// Adds the approved runtime, config and complete script profile to the SAME
    /// transaction as asset containers. Called only after restoring owned files.
    pub fn with_lua_backend(
        mut self,
        files: BackendFiles,
        reviewed: &LoaderState,
        observer: &mut Observer<'_>,
    ) -> Result<Self> {
        if !matches!(self.game, GAME | KH2_GAME | BBS_GAME) || files.game != self.game {
            return Err(Error::Unsupported(
                "LuaBackend configuration does not match the prepared game".into(),
            ));
        }
        if inspect_installation(&self.root, &[], observer)? != *reviewed {
            return Err(Error::Changed);
        }
        self.lua_review = Some(reviewed.clone());
        if files.dll.is_some() == reviewed.reuses_existing_runtime() {
            return Err(Error::Changed);
        }
        let mut staged = Vec::new();
        if let Some(dll) = files.dll {
            staged.push(("DBGHELP.dll", dll));
        }
        staged.push(("LuaBackend.toml", files.config));
        staged.push((".moogle-lua-kh1/profile.lua", files.dispatcher));
        let total = staged.len() as u64;
        for (index, (destination, bytes)) in staged.into_iter().enumerate() {
            check(observer, "staging-lua", index as u64, total)?;
            let staged_path = relative(format!("lua-{index}.bin"));
            let mut file = File::create_new(self.build.staging_root.join(staged_path.as_path()))?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            self.build.changes.push(StagedChange {
                destination: relative(destination),
                staged_path,
                new_digest: Digest::new(Sha256::digest(bytes).into()),
                original_digest: reviewed
                    .originals
                    .iter()
                    .find(|(name, _)| name == destination)
                    .and_then(|(_, digest)| *digest),
            });
        }
        self.validate(&self.build, observer)?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moogle_domain::{ModId, PatchOperation, VirtualPath};

    fn operation(path: &str, name: &str) -> PatchOperation {
        let package = ModId::new(name).unwrap();
        PatchOperation {
            source_mod: package.clone(),
            target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
            action: PatchAction::Replace(ContentRef {
                package,
                path: VirtualPath::new("content/script.lua").unwrap(),
                size: 1,
                digest: Digest::new([0; 32]),
            }),
        }
    }

    fn synthetic_dll(marker: u8) -> Vec<u8> {
        let pe_offset = 0x80_usize;
        let optional_size = 0xf0_u16;
        let mut bytes = vec![marker; pe_offset + 24 + usize::from(optional_size)];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[0x3c..0x40].copy_from_slice(&(pe_offset as u32).to_le_bytes());
        bytes[pe_offset..pe_offset + 4].copy_from_slice(b"PE\0\0");
        bytes[pe_offset + 4..pe_offset + 6].copy_from_slice(&0x8664_u16.to_le_bytes());
        bytes[pe_offset + 6..pe_offset + 8].copy_from_slice(&1_u16.to_le_bytes());
        bytes[pe_offset + 20..pe_offset + 22].copy_from_slice(&optional_size.to_le_bytes());
        bytes[pe_offset + 22..pe_offset + 24].copy_from_slice(&0x2022_u16.to_le_bytes());
        bytes[pe_offset + 24..pe_offset + 26].copy_from_slice(&0x20b_u16.to_le_bytes());
        bytes
    }

    fn write_existing_runtime(root: &Path) {
        std::fs::write(root.join(PANACEA_RUNTIME), synthetic_dll(0x31)).unwrap();
        std::fs::write(root.join(PANACEA_LUA_BACKEND), synthetic_dll(0x62)).unwrap();
        std::fs::write(
            root.join(PANACEA_SETTINGS),
            "mod_path=C:\\mods\n\nenable_cache=True\n",
        )
        .unwrap();
    }

    #[test]
    fn partition_keeps_highest_priority_duplicate_and_does_not_drop_assets() {
        let plan = PatchPlan::new(
            InstallationId::new(),
            vec![
                operation("scripts/shared.lua", "low"),
                operation("remastered/a/b", "asset"),
                operation("scripts/another.lua", "middle"),
                operation("scripts/SHARED.lua", "high"),
            ],
        )
        .unwrap();
        let (assets, scripts) = partition(&plan).unwrap();
        assert_eq!(assets.operations().len(), 1);
        assert_eq!(
            scripts
                .iter()
                .map(|s| s.content.package.as_str())
                .collect::<Vec<_>>(),
            vec!["middle", "high"]
        );
        for path in ["scripts/data.bin", "scripts/nested/file.lua"] {
            let plan = PatchPlan::new(InstallationId::new(), vec![operation(path, "bad")]).unwrap();
            assert!(partition(&plan).is_err());
        }
    }

    #[test]
    fn dispatcher_isolates_globals_and_runs_high_priority_last_without_callback_recursion() {
        let lua = mlua::Lua::new();
        lua.load("events = {}; function Record(value) events[#events+1] = value end")
            .exec()
            .unwrap();
        let code = dispatcher(&[
            ("low.lua".into(), "value='low'; function _OnInit() Record(value..'-init') end; function _OnFrame() Record(value) end".into()),
            ("no-callback.lua".into(), "value='isolated'".into()),
            ("high.lua".into(), "value='high'; function _OnInit() Record(value..'-init') end; function _OnFrame() Record(value) end".into()),
        ]);
        lua.load(code).exec().unwrap();
        lua.load("_OnInit(); _OnFrame(); assert(value == nil); assert(table.concat(events, ',') == 'low-init,high-init,low,high')").exec().unwrap();
    }

    #[test]
    fn callback_error_stops_all_subsequent_profile_callbacks() {
        let lua = mlua::Lua::new();
        lua.load("calls=0; logs=0; function ConsolePrint() logs=logs+1 end; function Record() calls=calls+1 end").exec().unwrap();
        lua.load(dispatcher(&[
            (
                "broken.lua".into(),
                "function _OnFrame() error('synthetic failure') end".into(),
            ),
            (
                "later.lua".into(),
                "function _OnFrame() Record() end".into(),
            ),
        ]))
        .exec()
        .unwrap();
        lua.load("_OnInit(); _OnFrame(); _OnFrame(); assert(calls == 0); assert(logs == 1)")
            .exec()
            .unwrap();
    }
    #[test]
    fn native_archive_must_match_the_pinned_release() {
        assert!(decode_archive(b"MZ fake runtime").is_err());
    }
    #[test]
    fn lua_literal_cannot_be_terminated_by_source() {
        assert_eq!(literal("a]]b]=]c"), "[==[\na]]b]=]c]==]");
    }
    #[test]
    fn configuration_is_owned_and_loads_only_the_selected_game() {
        let dir = TempDir::new().unwrap();
        for (game, selected) in [(GAME, "kh1"), (KH2_GAME, "kh2"), (BBS_GAME, "bbs")] {
            let parsed: toml::Table =
                toml::from_str(&configuration(dir.path(), game).unwrap()).unwrap();
            assert_eq!(
                parsed[selected]["scripts"][0]["relative"].as_bool(),
                Some(false)
            );
            for key in ["kh1", "kh2", "recom", "bbs", "kh3d"] {
                if key != selected {
                    assert!(parsed[key]["scripts"].as_array().unwrap().is_empty());
                }
            }
        }
        assert!(configuration(dir.path(), "unknown-game").is_err());
    }
    #[test]
    fn unmanaged_loader_is_reviewed_without_modifying_it() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("DBGHELP.dll"), b"another loader").unwrap();
        let reviewed = inspect_installation(dir.path(), &[], &mut |_| true).unwrap();
        assert_eq!(reviewed.replacement_files(), vec!["DBGHELP.dll"]);
        assert_eq!(
            std::fs::read(dir.path().join("DBGHELP.dll")).unwrap(),
            b"another loader"
        );
    }

    #[test]
    fn existing_panacea_and_lua_backend_are_hashed_for_reuse() {
        let dir = TempDir::new().unwrap();
        write_existing_runtime(dir.path());
        std::fs::write(dir.path().join("LuaBackend.toml"), b"previous config").unwrap();
        let first = inspect_installation(dir.path(), &[], &mut |_| true).unwrap();
        assert!(first.reuses_existing_runtime());
        assert_eq!(first.runtime_identity().len(), 3);
        assert_eq!(first.replacement_files(), ["LuaBackend.toml"]);
        std::fs::write(
            dir.path().join(PANACEA_SETTINGS),
            "mod_path=C:\\different-mods\n",
        )
        .unwrap();
        let second = inspect_installation(dir.path(), &[], &mut |_| true).unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn partial_or_malformed_existing_runtime_fails_closed() {
        for name in [PANACEA_SETTINGS, PANACEA_LUA_BACKEND] {
            let dir = TempDir::new().unwrap();
            std::fs::write(dir.path().join(name), b"present").unwrap();
            assert!(inspect_installation(dir.path(), &[], &mut |_| true).is_err());
        }
        let dir = TempDir::new().unwrap();
        write_existing_runtime(dir.path());
        std::fs::write(dir.path().join(PANACEA_SETTINGS), b"enable_cache=True\n").unwrap();
        assert!(inspect_installation(dir.path(), &[], &mut |_| true).is_err());
    }
}
