//! Declarative recipe inspection. Parsing a recipe does not imply we can build it.
use super::{ImportError, MAX_ASSETS, MAX_MANIFEST_BYTES, safe_virtual_path, validate_text};
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer};
use serde_yaml_ng::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LegacyManifest {
    pub title: String,
    #[serde(default)]
    pub specifications: Option<u32>,
    #[serde(default)]
    pub original_author: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub logo: Option<String>,
    #[serde(default)]
    pub game: Option<String>,
    #[serde(default)]
    pub is_collection: bool,
    #[serde(default)]
    pub collection_games: Vec<String>,
    #[serde(default)]
    pub dependencies: Option<Vec<LegacyDependency>>,
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LegacyDependency {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Asset {
    pub name: String,
    pub method: String,
    pub source: Vec<Source>,
    #[serde(default)]
    pub multi: Vec<Destination>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub package: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub game: Option<String>,
    #[serde(default, rename = "motionsetType")]
    pub motionset_type: Option<LegacyMotionsetType>,
    #[serde(default, rename = "collectionOptional")]
    pub collection_optional: bool,
    // The public AssetFile schema exposes these source-only fields at every
    // level. The traditional patcher ignores them on a root asset, so retain
    // that compatibility without letting them alter the native recipe.
    #[serde(default, rename = "language")]
    pub _language: Option<String>,
    #[serde(default, rename = "isSwizzled")]
    pub _is_swizzled: bool,
    #[serde(default, rename = "index")]
    pub _index: Option<u32>,
    // Type is metadata on top-level copy operations, not a transformation.
    #[serde(default, rename = "type")]
    pub _kind: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Asset {
    pub(super) fn applies_to_pc(&self) -> bool {
        self.platform.as_deref() != Some("ps2")
    }
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Destination {
    pub name: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Source {
    // A container child may be selected by index instead of name. A source file
    // still requires its name; validation depends on its position in the tree.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub index: Option<u32>,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub source: Vec<Source>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default, rename = "isSwizzled")]
    pub is_swizzled: bool,
    #[serde(default)]
    pub highdef: Option<String>,
    #[serde(default, rename = "motionsetType")]
    pub motionset_type: Option<LegacyMotionsetType>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LegacyMotionsetType {
    Default,
    Player,
    Raw,
}

impl<'de> Deserialize<'de> for LegacyMotionsetType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct MotionsetVisitor;

        impl Visitor<'_> for MotionsetVisitor {
            type Value = LegacyMotionsetType;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("Default, Player, Raw, or their numeric value 0, 1, or 2")
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                match value.to_ascii_lowercase().as_str() {
                    "default" => Ok(LegacyMotionsetType::Default),
                    "player" => Ok(LegacyMotionsetType::Player),
                    "raw" => Ok(LegacyMotionsetType::Raw),
                    _ => Err(E::invalid_value(de::Unexpected::Str(value), &self)),
                }
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                match value {
                    0 => Ok(LegacyMotionsetType::Default),
                    1 => Ok(LegacyMotionsetType::Player),
                    2 => Ok(LegacyMotionsetType::Raw),
                    _ => Err(E::invalid_value(de::Unexpected::Unsigned(value), &self)),
                }
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                u64::try_from(value)
                    .map_err(|_| E::invalid_value(de::Unexpected::Signed(value), &self))
                    .and_then(|value| self.visit_u64(value))
            }
        }

        deserializer.deserialize_any(MotionsetVisitor)
    }
}

#[derive(Debug, Clone)]
pub(super) struct NativeAsset {
    pub target: String,
    pub package: Option<String>,
    pub action: NativeAction,
    pub target_is_optional: bool,
    pub option_id: Option<String>,
    pub option_name: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) enum NativeAction {
    Copy(String),
    CopyOriginal(String),
    BdScript(String),
    Imgd(NativeImageSource),
    Fac(Vec<NativeImageSource>),
    Imgz(Vec<NativeIndexedImageSource>),
    Archive(ArchiveTree),
    BbsArc(ArchiveTree),
    ListPatch {
        kind: NativeListPatchKind,
        source: String,
    },
    RootListPatch {
        kind: NativeListPatchKind,
        sources: Vec<String>,
    },
    MessagePatch {
        language: NativeMessageLanguage,
        source: String,
    },
    SpawnPoint {
        source: String,
    },
    AreaDataScript {
        sources: Vec<String>,
    },
    SynthesisPatch {
        kind: NativeSynthesisPatchKind,
        sources: Vec<String>,
    },
    Kh1ArdResource {
        sources: Vec<String>,
    },
}

#[derive(Debug, Clone)]
pub(super) struct NativeImageSource {
    pub path: String,
    pub swizzled: bool,
}

#[derive(Debug, Clone)]
pub(super) struct NativeIndexedImageSource {
    pub index: u32,
    pub image: NativeImageSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NativeSynthesisPatchKind {
    Recipe,
    Condition,
    Level,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NativeListPatchKind {
    Treasure,
    Command,
    Skeleton,
    ObjectEntry,
    LocalSet,
    Item,
    Shop,
    Libretto,
    Selection,
    FormLevel,
    LevelParams,
    LevelUp,
    Bonus,
    Prize,
    BattleLevel,
    Magic,
    Limit,
    Voice,
    EnemyParams,
    SystemParams,
    AttackParams,
    SoundInfo,
    Went,
    Member,
    AreaInfo,
    Place,
    Jigsaw,
    Fmab,
    PartyParams,
    PlayerParams,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NativeMessageLanguage {
    En,
    Fr,
    Gr,
    It,
    Sp,
    Jp,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum NativeSelector {
    Position(u32),
    Named { kind: u16, name: String },
    Name(String),
}

#[derive(Debug, Clone)]
pub(super) struct ArchiveTree {
    pub motionset_type: Option<LegacyMotionsetType>,
    pub entries: Vec<ArchiveTreeEntry>,
}

#[derive(Debug, Clone)]
pub(super) struct ArchiveTreeEntry {
    pub selector: NativeSelector,
    pub action: NativeAction,
}

pub(super) fn parse(bytes: &[u8]) -> Result<LegacyManifest, ImportError> {
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(ImportError::ManifestTooLarge);
    }
    // Inspect the bounded YAML value before recursively deserializing the recipe.
    // This also bounds aliases expanded by serde_yaml and future unknown fields.
    let value: Value = serde_yaml_ng::from_slice(bytes)
        .map_err(|error| ImportError::Manifest(error.to_string()))?;
    fn budget(value: &Value, depth: usize, remaining: &mut usize) -> Result<(), ImportError> {
        if depth > 32 || *remaining == 0 {
            return Err(ImportError::TooLarge);
        }
        *remaining -= 1;
        match value {
            Value::Sequence(values) => {
                for value in values {
                    budget(value, depth + 1, remaining)?;
                }
            }
            Value::Mapping(values) => {
                for (key, value) in values {
                    budget(key, depth + 1, remaining)?;
                    budget(value, depth + 1, remaining)?;
                }
            }
            Value::Tagged(_) => {
                return Err(ImportError::Manifest("YAML tags are not supported".into()));
            }
            _ => (),
        }
        Ok(())
    }
    budget(&value, 0, &mut 500_000)?;
    let mut manifest: LegacyManifest = serde_yaml_ng::from_value(value)
        .map_err(|error| ImportError::Manifest(error.to_string()))?;
    validate_text("title", &manifest.title)?;
    if manifest.specifications.is_some_and(|version| version > 1) {
        return Err(ImportError::Manifest(
            "This mod.yml uses a newer unsupported specification version.".into(),
        ));
    }
    if let Some(logo) = &mut manifest.logo {
        *logo = normalize_path(logo)?;
    }
    if let Some(dependencies) = &mut manifest.dependencies {
        if dependencies.len() > 1_024 {
            return Err(ImportError::TooLarge);
        }
        let mut unique = BTreeSet::new();
        for dependency in dependencies {
            dependency.name = normalize_dependency_name(&dependency.name)?;
            if !unique.insert(dependency.name.clone()) {
                return Err(ImportError::Manifest(
                    "A dependency may only be declared once.".into(),
                ));
            }
        }
    }
    if manifest.assets.is_empty() || manifest.assets.len() > MAX_ASSETS {
        return Err(ImportError::TooLarge);
    }
    let mut targets = 0;
    if manifest.collection_games.len() > 32 {
        return Err(ImportError::TooLarge);
    }
    for game in &mut manifest.collection_games {
        *game = game.trim().to_owned();
        validate_text("collectionGames", game)?;
    }
    for asset in &mut manifest.assets {
        asset.name = normalize_path(&asset.name)?;
        validate_text("method", &asset.method)?;
        asset.platform = match asset.platform.take() {
            None => None,
            Some(value) => {
                let value = value.trim().to_ascii_lowercase();
                match value.as_str() {
                    "" | "both" => None,
                    "pc" | "ps2" => Some(value),
                    _ => {
                        return Err(ImportError::Manifest(
                            "An asset platform must be pc, ps2, both, or empty.".into(),
                        ));
                    }
                }
            }
        };
        if asset.motionset_type.is_some() && !matches!(asset.method.as_str(), "bar" | "binarc") {
            return Err(ImportError::Manifest(
                "motionsetType is valid only on a BAR or binarc recipe.".into(),
            ));
        }
        targets += 1 + asset.multi.len();
        if targets > MAX_ASSETS {
            return Err(ImportError::TooLarge);
        }
        for target in &mut asset.multi {
            target.name = normalize_path(&target.name)?;
        }
        for source in &mut asset.source {
            normalize_source(source)?;
        }
        if let Some(package) = &mut asset.package {
            if package.is_empty()
                || package.len() > 128
                || !package
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
            {
                return Err(ImportError::Manifest(
                    "An asset package must be a portable identifier.".into(),
                ));
            }
            package.make_ascii_lowercase();
        }
        if let Some(game) = &mut asset.game {
            *game = game.trim().to_owned();
            validate_text("asset.game", game)?;
        }
    }
    Ok(manifest)
}

fn normalize_dependency_name(name: &str) -> Result<String, ImportError> {
    let name = name.trim().trim_end_matches(".git").to_ascii_lowercase();
    let mut parts = name.split('/');
    let owner = parts.next().unwrap_or_default();
    let repository = parts.next().unwrap_or_default();
    let valid_part = |part: &str| {
        !part.is_empty()
            && part.len() <= 100
            && !matches!(part, "." | "..")
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };
    if parts.next().is_some() || !valid_part(owner) || !valid_part(repository) {
        return Err(ImportError::Manifest(
            "A dependency name must use the portable GitHub owner/repository form.".into(),
        ));
    }
    Ok(format!("{owner}/{repository}"))
}

fn normalize_path(path: &str) -> Result<String, ImportError> {
    let path = path.replace('\\', "/");
    safe_virtual_path(&path)?;
    Ok(path)
}

fn normalize_source(source: &mut Source) -> Result<(), ImportError> {
    if let Some(method) = &source.method {
        validate_text("method", method)?;
        if source.source.is_empty() {
            return Err(ImportError::Manifest("a transform requires source".into()));
        }
    } else if source.name.is_empty() || !source.source.is_empty() {
        return Err(ImportError::Manifest(
            "a source file requires a name and cannot contain nested sources without a method"
                .into(),
        ));
    }
    if source.motionset_type.is_some()
        && !matches!(source.method.as_deref(), Some("bar" | "binarc"))
    {
        return Err(ImportError::Manifest(
            "motionsetType is valid only on a BAR or binarc recipe.".into(),
        ));
    }
    if !source.name.is_empty() {
        source.name = normalize_path(&source.name)?;
    }
    if let Some(highdef) = &mut source.highdef {
        *highdef = normalize_path(highdef)?;
    }
    for child in &mut source.source {
        normalize_source(child)?;
    }
    Ok(())
}

impl LegacyManifest {
    pub fn target_paths(&self) -> Vec<String> {
        self.assets
            .iter()
            .filter(|asset| asset.applies_to_pc())
            .flat_map(|asset| {
                std::iter::once(asset.name.clone())
                    .chain(asset.multi.iter().map(|target| target.name.clone()))
            })
            .collect()
    }

    pub fn unsupported_methods(&self) -> BTreeSet<String> {
        fn walk(source: &Source, result: &mut BTreeSet<String>) {
            if let Some(method) = &source.method
                && !matches!(
                    method.as_str(),
                    "copy"
                        | "bar"
                        | "binarc"
                        | "listpatch"
                        | "kh2msg"
                        | "spawnpoint"
                        | "areadatascript"
                        | "synthpatch"
                        | "bdscript"
                        | "imd"
                        | "imgd"
                        | "fac"
                        | "imz"
                        | "imgz"
                        | "bbsarc"
                )
            {
                result.insert(method.clone());
            }
            for child in &source.source {
                walk(child, result);
            }
        }
        let mut result = BTreeSet::new();
        for asset in self.assets.iter().filter(|asset| asset.applies_to_pc()) {
            if !matches!(
                asset.method.as_str(),
                "copy"
                    | "bar"
                    | "binarc"
                    | "listpatch"
                    | "synthpatch"
                    | "kh1ardresource"
                    | "bdscript"
                    | "imd"
                    | "imgd"
                    | "fac"
                    | "imz"
                    | "imgz"
                    | "bbsarc"
            ) {
                result.insert(asset.method.clone());
            }
            for source in &asset.source {
                walk(source, &mut result);
            }
        }
        result
    }

    pub fn copy_blockers(&self) -> Vec<String> {
        let mut issues = BTreeSet::new();
        for asset in self.assets.iter().filter(|asset| asset.applies_to_pc()) {
            if !asset.extra.is_empty() || asset.multi.iter().any(|target| !target.extra.is_empty())
            {
                issues.insert(
                    "The mod declares asset options that are not supported yet.".to_owned(),
                );
            }
            if asset.method == "copy"
                && (asset.source.len() != 1
                    || asset.source.iter().any(|source| {
                        source.name.is_empty()
                            || source.index.is_some()
                            || source.method.is_some()
                            || !source.source.is_empty()
                            || !source.extra.is_empty()
                            || source.is_swizzled
                    }))
            {
                issues.insert(
                    "A copy requires exactly one source file without nested transformations."
                        .to_owned(),
                );
            }
        }
        issues.into_iter().collect()
    }

    /// Converts the independently documented copy/archive/list subset into a
    /// native recipe tree.
    pub fn native_assets(&self) -> Result<Vec<NativeAsset>, ImportError> {
        if let Some(method) = self.unsupported_methods().into_iter().next() {
            return Err(ImportError::UnsupportedMethod(method));
        }
        if let Some(blocker) = self.copy_blockers().into_iter().next() {
            return Err(ImportError::Manifest(blocker));
        }
        fn copy_action(source: &Source) -> Result<NativeAction, ImportError> {
            if source.name.is_empty()
                || source.index.is_some()
                || source.method.is_some()
                || !source.source.is_empty()
                || !source.extra.is_empty()
                || source.language.is_some()
                || source.is_swizzled
            {
                return Err(ImportError::Manifest(
                    "A copy leaf must contain exactly one plain source path.".into(),
                ));
            }
            match source.kind.as_deref() {
                Some(kind) if kind.eq_ignore_ascii_case("internal") => {
                    Ok(NativeAction::CopyOriginal(source.name.clone()))
                }
                _ => Ok(NativeAction::Copy(source.name.clone())),
            }
        }
        fn bd_script_source(source: &Source) -> Result<String, ImportError> {
            if !source
                .kind
                .as_deref()
                .is_some_and(|kind| kind.eq_ignore_ascii_case("bdx"))
                || source.source.len() != 1
            {
                return Err(ImportError::Manifest(
                    "A BDX archive entry requires exactly one bdscript source and an entry type of Bdx."
                        .into(),
                ));
            }
            let script = &source.source[0];
            if script.name.is_empty()
                || script.index.is_some()
                || script.method.is_some()
                || !script.source.is_empty()
                || script.kind.is_some()
                || script.language.is_some()
                || !script.extra.is_empty()
                || script.is_swizzled
            {
                return Err(ImportError::Manifest(
                    "A bdscript source must be one plain script file.".into(),
                ));
            }
            Ok(script.name.clone())
        }
        fn root_bd_script(asset: &Asset) -> Result<String, ImportError> {
            if asset.source.len() != 1 {
                return Err(ImportError::Manifest(
                    "A root bdscript operation requires exactly one script source.".into(),
                ));
            }
            let script = &asset.source[0];
            if script.name.is_empty()
                || script.index.is_some()
                || script.method.is_some()
                || !script.source.is_empty()
                || script.kind.is_some()
                || script.language.is_some()
                || !script.extra.is_empty()
                || script.is_swizzled
            {
                return Err(ImportError::Manifest(
                    "A root bdscript source must be one plain script file.".into(),
                ));
            }
            Ok(script.name.clone())
        }
        fn image_source(source: &Source) -> Result<NativeImageSource, ImportError> {
            if source.name.is_empty()
                || source.index.is_some()
                || source.method.is_some()
                || !source.source.is_empty()
                || source.kind.is_some()
                || source.language.is_some()
                || !source.extra.is_empty()
            {
                return Err(ImportError::Manifest(
                    "An image input must contain one plain PNG or IMGD source path and optional isSwizzled metadata."
                        .into(),
                ));
            }
            Ok(NativeImageSource {
                // Legacy image recipes may carry a PC-specific high-definition
                // source alongside the original console-sized image. This
                // importer only materializes PC variants, so prefer that source
                // when present instead of silently packaging the low-resolution
                // fallback.
                path: source.highdef.as_ref().unwrap_or(&source.name).clone(),
                swizzled: source.is_swizzled,
            })
        }
        fn image_action(method: &str, sources: &[Source]) -> Result<NativeAction, ImportError> {
            if sources.is_empty() || (!method.eq_ignore_ascii_case("fac") && sources.len() != 1) {
                return Err(ImportError::Manifest(
                    "IMGD requires one image source; FAC requires at least one image source."
                        .into(),
                ));
            }
            let images = sources
                .iter()
                .map(image_source)
                .collect::<Result<Vec<_>, _>>()?;
            if method.eq_ignore_ascii_case("fac") {
                Ok(NativeAction::Fac(images))
            } else {
                let image = images.into_iter().next().ok_or_else(|| {
                    ImportError::Manifest("IMGD requires one image source.".into())
                })?;
                Ok(NativeAction::Imgd(image))
            }
        }
        fn imgz_action(sources: &[Source]) -> Result<NativeAction, ImportError> {
            if sources.is_empty() {
                return Err(ImportError::Manifest(
                    "IMGZ requires at least one image source.".into(),
                ));
            }
            let mut next_index = 0_u32;
            let mut images = Vec::with_capacity(sources.len());
            let mut seen = BTreeSet::new();
            let max_images = u32::try_from(moogle_formats_kh2_image::MAX_IMGZ_IMAGES)
                .map_err(|_| ImportError::Manifest("The IMGZ safety limit is invalid.".into()))?;
            for source in sources {
                if source.name.is_empty()
                    || source.method.is_some()
                    || !source.source.is_empty()
                    || source.kind.is_some()
                    || source.language.is_some()
                    || !source.extra.is_empty()
                {
                    return Err(ImportError::Manifest(
                        "An IMGZ input must contain one plain PNG or IMGD source path, an optional index, and optional isSwizzled metadata."
                            .into(),
                    ));
                }
                // The established image-patch data contract treats zero like
                // an omitted index: only a positive value moves the cursor.
                // This matters when generated manifests serialize the default
                // zero explicitly after an earlier image.
                let index = source
                    .index
                    .filter(|index| *index > 0)
                    .unwrap_or(next_index);
                if index >= max_images {
                    return Err(ImportError::Manifest(
                        "An IMGZ image index exceeds the supported safety limit.".into(),
                    ));
                }
                if !seen.insert(index) {
                    return Err(ImportError::Manifest(
                        "An IMGZ recipe selects the same image more than once.".into(),
                    ));
                }
                images.push(NativeIndexedImageSource {
                    index,
                    image: NativeImageSource {
                        path: source.highdef.as_ref().unwrap_or(&source.name).clone(),
                        swizzled: source.is_swizzled,
                    },
                });
                next_index = index.checked_add(1).ok_or_else(|| {
                    ImportError::Manifest("An IMGZ image index overflowed.".into())
                })?;
            }
            Ok(NativeAction::Imgz(images))
        }
        fn selector(source: &Source) -> Result<NativeSelector, ImportError> {
            if let Some(position) = source.index {
                if !source.name.is_empty() {
                    return Err(ImportError::Manifest(
                        "An indexed archive selector cannot also declare a name.".into(),
                    ));
                }
                return Ok(NativeSelector::Position(position));
            }
            // The established AssetFile schema initializes an omitted signed
            // index to zero. Existing recipes can therefore address the first
            // BAR entry by omitting both selector fields. Preserve that data
            // contract explicitly instead of depending on a language default.
            if source.name.is_empty() {
                return Ok(NativeSelector::Position(0));
            }
            if source.name.len() > 4
                || !source.name.bytes().all(|byte| byte.is_ascii_graphic())
                || source.name.contains('/')
            {
                return Err(ImportError::Manifest(
                    "A named archive selector requires one to four printable ASCII bytes.".into(),
                ));
            }
            let kind = match source
                .kind
                .as_deref()
                .map(str::to_ascii_lowercase)
                .as_deref()
            {
                Some("dummy") => 0,
                Some("binary") => 1,
                Some("list") => 2,
                Some("bdx") => 3,
                Some("model") => 4,
                Some("drawoctaltree") => 5,
                Some("collisionoctaltree") => 6,
                Some("modeltexture") => 7,
                Some("dpx") => 8,
                Some("motion") => 9,
                Some("tim2") => 10,
                Some("cameraoctaltree") => 11,
                Some("areadataspawn") => 12,
                Some("areadatascript") => 13,
                Some("fogcolor") => 14,
                Some("coloroctaltree") => 15,
                Some("motiontriggers") => 16,
                Some("anb") => 17,
                Some("pax") => 18,
                Some("mapcollision2") => 19,
                Some("motionset") => 20,
                Some("bgobjplacement") => 21,
                Some("event") => 22,
                Some("modelcollision") => 23,
                Some("imgd") => 24,
                Some("seqd") => 25,
                Some("layout") => 28,
                Some("imgz") => 29,
                Some("animationmap") => 30,
                Some("seb") => 31,
                Some("wd") => 32,
                Some("unknown33") => 33,
                Some("iopvoice") => 34,
                Some("rawbitmap") => 36,
                Some("memorycard") => 37,
                Some("wrappedcollisiondata") => 38,
                Some("unknown39") => 39,
                Some("unknown40") => 40,
                Some("unknown41") => 41,
                Some("minigame") => 42,
                Some("jimidata") => 43,
                Some("progress") => 44,
                Some("synthesis") => 45,
                Some("barunknown") => 46,
                Some("vibration") => 47,
                Some("vag") => 48,
                _ => {
                    return Err(ImportError::Manifest(
                        "This symbolic archive entry type does not have a verified numeric mapping."
                            .into(),
                    ));
                }
            };
            Ok(NativeSelector::Named {
                kind,
                name: source.name.clone(),
            })
        }
        fn list_patch_kind(kind: Option<&str>) -> Result<NativeListPatchKind, ImportError> {
            match kind.map(str::to_ascii_lowercase).as_deref() {
                Some("trsr") => Ok(NativeListPatchKind::Treasure),
                Some("cmd") => Ok(NativeListPatchKind::Command),
                Some("sklt") => Ok(NativeListPatchKind::Skeleton),
                Some("objentry") => Ok(NativeListPatchKind::ObjectEntry),
                Some("localset") => Ok(NativeListPatchKind::LocalSet),
                Some("item") => Ok(NativeListPatchKind::Item),
                Some("shop") => Ok(NativeListPatchKind::Shop),
                Some("libretto") => Ok(NativeListPatchKind::Libretto),
                Some("slct") => Ok(NativeListPatchKind::Selection),
                Some("fmlv") => Ok(NativeListPatchKind::FormLevel),
                Some("lvpm") => Ok(NativeListPatchKind::LevelParams),
                Some("lvup") => Ok(NativeListPatchKind::LevelUp),
                Some("bons") => Ok(NativeListPatchKind::Bonus),
                Some("przt") => Ok(NativeListPatchKind::Prize),
                Some("btlv") => Ok(NativeListPatchKind::BattleLevel),
                Some("magc") => Ok(NativeListPatchKind::Magic),
                Some("limt") => Ok(NativeListPatchKind::Limit),
                Some("vtbl") => Ok(NativeListPatchKind::Voice),
                Some("enmp") => Ok(NativeListPatchKind::EnemyParams),
                Some("sstm") => Ok(NativeListPatchKind::SystemParams),
                Some("atkp") => Ok(NativeListPatchKind::AttackParams),
                Some("soundinfo") => Ok(NativeListPatchKind::SoundInfo),
                Some("went") => Ok(NativeListPatchKind::Went),
                Some("memt") => Ok(NativeListPatchKind::Member),
                Some("arif") => Ok(NativeListPatchKind::AreaInfo),
                Some("place") => Ok(NativeListPatchKind::Place),
                Some("jigsaw") => Ok(NativeListPatchKind::Jigsaw),
                Some("fmab") => Ok(NativeListPatchKind::Fmab),
                Some("prty") => Ok(NativeListPatchKind::PartyParams),
                Some("plrp") => Ok(NativeListPatchKind::PlayerParams),
                Some(kind) => Err(ImportError::UnsupportedMethod(format!("listpatch/{kind}"))),
                None => Err(ImportError::Manifest(
                    "A list patch source must declare its table type.".into(),
                )),
            }
        }
        fn list_patch(source: &Source) -> Result<NativeAction, ImportError> {
            if !source
                .kind
                .as_deref()
                .is_some_and(|kind| kind.eq_ignore_ascii_case("list"))
                || source.source.len() != 1
            {
                return Err(ImportError::Manifest(
                    "A list patch requires one source and an archive entry type of List.".into(),
                ));
            }
            let patch = &source.source[0];
            if patch.name.is_empty()
                || patch.index.is_some()
                || patch.method.is_some()
                || !patch.source.is_empty()
                || patch.language.is_some()
                || !patch.extra.is_empty()
                || patch.is_swizzled
            {
                return Err(ImportError::Manifest(
                    "A list patch source must be one plain YAML file.".into(),
                ));
            }
            let kind = list_patch_kind(patch.kind.as_deref())?;
            Ok(NativeAction::ListPatch {
                kind,
                source: patch.name.clone(),
            })
        }
        fn root_list_patch(asset: &Asset) -> Result<NativeAction, ImportError> {
            if asset.source.is_empty() {
                return Err(ImportError::Manifest(
                    "A root list patch requires at least one declarative source.".into(),
                ));
            }
            let mut expected = None;
            let sources = asset
                .source
                .iter()
                .map(|patch| {
                    if patch.name.is_empty()
                        || patch.index.is_some()
                        || patch.method.is_some()
                        || !patch.source.is_empty()
                        || patch.language.is_some()
                        || !patch.extra.is_empty()
                        || patch.is_swizzled
                    {
                        return Err(ImportError::Manifest(
                            "A root list patch source must be one plain declarative file.".into(),
                        ));
                    }
                    let actual = list_patch_kind(patch.kind.as_deref())?;
                    if !matches!(
                        actual,
                        NativeListPatchKind::ObjectEntry
                            | NativeListPatchKind::Selection
                            | NativeListPatchKind::Jigsaw
                    ) {
                        return Err(ImportError::UnsupportedMethod(format!(
                            "root-listpatch/{}",
                            patch.kind.as_deref().unwrap_or("unknown")
                        )));
                    }
                    if expected.is_some_and(|expected| expected != actual) {
                        return Err(ImportError::Manifest(
                            "A root list patch cannot mix table types.".into(),
                        ));
                    }
                    expected = Some(actual);
                    Ok(patch.name.clone())
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(NativeAction::RootListPatch {
                kind: expected.expect("a non-empty root list patch has a table type"),
                sources,
            })
        }
        fn kh1_ard_resource(asset: &Asset) -> Result<NativeAction, ImportError> {
            if asset.source.is_empty() {
                return Err(ImportError::Manifest(
                    "A KH1 ARD resource patch requires at least one YAML source.".into(),
                ));
            }
            let sources = asset
                .source
                .iter()
                .map(|source| {
                    if source.name.is_empty()
                        || source.index.is_some()
                        || source.method.is_some()
                        || !source.source.is_empty()
                        || source.kind.is_some()
                        || source.language.is_some()
                        || !source.extra.is_empty()
                        || source.is_swizzled
                    {
                        return Err(ImportError::Manifest(
                            "A KH1 ARD resource patch source must be one plain YAML file.".into(),
                        ));
                    }
                    Ok(source.name.clone())
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(NativeAction::Kh1ArdResource { sources })
        }
        fn message_patch(source: &Source) -> Result<NativeAction, ImportError> {
            if !source
                .kind
                .as_deref()
                .is_some_and(|kind| kind.eq_ignore_ascii_case("list"))
                || source.source.len() != 1
            {
                return Err(ImportError::Manifest(
                    "A KH2 message patch requires one source and an archive entry type of List."
                        .into(),
                ));
            }
            let patch = &source.source[0];
            if patch.name.is_empty()
                || patch.index.is_some()
                || patch.method.is_some()
                || !patch.source.is_empty()
                || patch.kind.is_some()
                || !patch.extra.is_empty()
                || patch.is_swizzled
            {
                return Err(ImportError::Manifest(
                    "A KH2 message patch source must be one plain YAML file with a language."
                        .into(),
                ));
            }
            let language = match patch
                .language
                .as_deref()
                .map(str::to_ascii_lowercase)
                .as_deref()
            {
                Some("en") => NativeMessageLanguage::En,
                Some("fr") => NativeMessageLanguage::Fr,
                Some("gr") | Some("de") => NativeMessageLanguage::Gr,
                Some("it") => NativeMessageLanguage::It,
                Some("sp") | Some("es") => NativeMessageLanguage::Sp,
                Some("jp") | Some("ja") => NativeMessageLanguage::Jp,
                Some(language) => {
                    return Err(ImportError::UnsupportedMethod(format!(
                        "kh2msg/language/{language}"
                    )));
                }
                None => {
                    return Err(ImportError::Manifest(
                        "A KH2 message patch source must declare its language.".into(),
                    ));
                }
            };
            Ok(NativeAction::MessagePatch {
                language,
                source: patch.name.clone(),
            })
        }
        fn spawn_point(source: &Source) -> Result<NativeAction, ImportError> {
            if !source
                .kind
                .as_deref()
                .is_some_and(|kind| kind.eq_ignore_ascii_case("areadataspawn"))
                || source.source.len() != 1
            {
                return Err(ImportError::Manifest(
                    "A spawnpoint recipe requires one source and an archive entry type of AreaDataSpawn."
                        .into(),
                ));
            }
            let yaml = &source.source[0];
            if yaml.name.is_empty()
                || yaml.index.is_some()
                || yaml.method.is_some()
                || !yaml.source.is_empty()
                || yaml.kind.is_some()
                || yaml.language.is_some()
                || !yaml.extra.is_empty()
                || yaml.is_swizzled
            {
                return Err(ImportError::Manifest(
                    "A spawnpoint source must be one plain YAML file.".into(),
                ));
            }
            Ok(NativeAction::SpawnPoint {
                source: yaml.name.clone(),
            })
        }
        fn area_data_script(source: &Source) -> Result<NativeAction, ImportError> {
            if !source
                .kind
                .as_deref()
                .is_some_and(|kind| kind.eq_ignore_ascii_case("areadatascript"))
                || source.source.is_empty()
            {
                return Err(ImportError::Manifest(
                    "An area-data script recipe requires at least one source and an archive entry type of AreaDataScript."
                        .into(),
                ));
            }
            let sources = source
                .source
                .iter()
                .map(|script| {
                    if script.name.is_empty()
                        || script.index.is_some()
                        || script.method.is_some()
                        || !script.source.is_empty()
                        || script.kind.is_some()
                        || script.language.is_some()
                        || !script.extra.is_empty()
                        || script.is_swizzled
                    {
                        return Err(ImportError::Manifest(
                            "An area-data script source must be one plain declarative file.".into(),
                        ));
                    }
                    Ok(script.name.clone())
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(NativeAction::AreaDataScript { sources })
        }
        fn synthesis_patch(source: &Source) -> Result<NativeAction, ImportError> {
            if !source
                .kind
                .as_deref()
                .is_some_and(|kind| kind.eq_ignore_ascii_case("synthesis"))
                || source.source.is_empty()
            {
                return Err(ImportError::Manifest(
                    "A synthesis patch requires at least one source and an archive entry type of Synthesis."
                        .into(),
                ));
            }
            let expected = match source.name.to_ascii_lowercase().as_str() {
                "reci" => NativeSynthesisPatchKind::Recipe,
                "cond" => NativeSynthesisPatchKind::Condition,
                "leve" => NativeSynthesisPatchKind::Level,
                _ => {
                    return Err(ImportError::Manifest(
                        "A synthesis patch must target reci, cond, or leve in mixdata.bar.".into(),
                    ));
                }
            };
            let sources = source
                .source
                .iter()
                .map(|patch| {
                    if patch.name.is_empty()
                        || patch.index.is_some()
                        || patch.method.is_some()
                        || !patch.source.is_empty()
                        || patch.language.is_some()
                        || !patch.extra.is_empty()
                        || patch.is_swizzled
                    {
                        return Err(ImportError::Manifest(
                            "A synthesis patch source must be one plain YAML file with a table type."
                                .into(),
                        ));
                    }
                    let actual = match patch
                        .kind
                        .as_deref()
                        .map(str::to_ascii_lowercase)
                        .as_deref()
                    {
                        Some("recipe") => NativeSynthesisPatchKind::Recipe,
                        Some("condition") => NativeSynthesisPatchKind::Condition,
                        Some("level") => NativeSynthesisPatchKind::Level,
                        _ => {
                            return Err(ImportError::Manifest(
                                "A synthesis patch source type must be recipe, condition, or level."
                                    .into(),
                            ));
                        }
                    };
                    if actual != expected {
                        return Err(ImportError::Manifest(
                            "A synthesis patch source type does not match its target entry."
                                .into(),
                        ));
                    }
                    Ok(patch.name.clone())
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(NativeAction::SynthesisPatch {
                kind: expected,
                sources,
            })
        }
        fn root_synthesis_patch(asset: &Asset) -> Result<NativeAction, ImportError> {
            if asset.source.is_empty() {
                return Err(ImportError::Manifest(
                    "A root synthesis patch requires at least one declarative source.".into(),
                ));
            }
            let mut expected = None;
            let sources = asset
                .source
                .iter()
                .map(|patch| {
                    if patch.name.is_empty()
                        || patch.index.is_some()
                        || patch.method.is_some()
                        || !patch.source.is_empty()
                        || patch.language.is_some()
                        || !patch.extra.is_empty()
                        || patch.is_swizzled
                    {
                        return Err(ImportError::Manifest(
                            "A root synthesis patch source must be one plain YAML file with a table type."
                                .into(),
                        ));
                    }
                    let actual = match patch
                        .kind
                        .as_deref()
                        .map(str::to_ascii_lowercase)
                        .as_deref()
                    {
                        Some("recipe") => NativeSynthesisPatchKind::Recipe,
                        Some("condition") => NativeSynthesisPatchKind::Condition,
                        Some("level") => NativeSynthesisPatchKind::Level,
                        _ => {
                            return Err(ImportError::Manifest(
                                "A synthesis patch source type must be recipe, condition, or level."
                                    .into(),
                            ));
                        }
                    };
                    if expected.is_some_and(|expected| expected != actual) {
                        return Err(ImportError::Manifest(
                            "A root synthesis patch cannot mix table types.".into(),
                        ));
                    }
                    expected = Some(actual);
                    Ok(patch.name.clone())
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(NativeAction::SynthesisPatch {
                kind: expected.expect("a non-empty synthesis patch has a table type"),
                sources,
            })
        }
        fn entry(source: &Source) -> Result<ArchiveTreeEntry, ImportError> {
            let selector = selector(source)?;
            if !source.extra.is_empty() || source.is_swizzled {
                return Err(ImportError::Manifest(
                    "Archive entries cannot contain unknown options.".into(),
                ));
            }
            let action = match source.method.as_deref() {
                Some("copy") if source.source.len() == 1 => copy_action(&source.source[0])?,
                Some("bar" | "binarc") if !source.source.is_empty() => {
                    NativeAction::Archive(ArchiveTree {
                        motionset_type: source.motionset_type,
                        entries: source.source.iter().map(entry).collect::<Result<_, _>>()?,
                    })
                }
                Some("listpatch") => list_patch(source)?,
                Some("kh2msg") => message_patch(source)?,
                Some("spawnpoint") => spawn_point(source)?,
                Some("areadatascript") => area_data_script(source)?,
                Some("synthpatch") => synthesis_patch(source)?,
                Some("bdscript") => NativeAction::BdScript(bd_script_source(source)?),
                Some(method @ ("imd" | "imgd" | "fac")) => image_action(method, &source.source)?,
                Some("imz" | "imgz") => imgz_action(&source.source)?,
                Some("copy") => {
                    return Err(ImportError::Manifest(
                        "An archive copy entry requires exactly one source file.".into(),
                    ));
                }
                Some("bar" | "binarc") => {
                    return Err(ImportError::Manifest("An archive recipe is empty.".into()));
                }
                Some(method) => return Err(ImportError::UnsupportedMethod(method.to_owned())),
                None => {
                    return Err(ImportError::Manifest(
                        "An archive entry requires a method.".into(),
                    ));
                }
            };
            Ok(ArchiveTreeEntry { selector, action })
        }
        fn bbs_arc_entry(source: &Source) -> Result<ArchiveTreeEntry, ImportError> {
            if source.index.is_some()
                || !moogle_formats_bbs_arc::valid_name(&source.name)
                || source.kind.is_some()
                || source.language.is_some()
                || !source.extra.is_empty()
                || source.is_swizzled
            {
                return Err(ImportError::Manifest(
                    "A BBS ARC selector requires a plain printable ASCII file name of at most 16 bytes."
                        .into(),
                ));
            }
            let action = match source.method.as_deref() {
                Some("copy") if source.source.len() == 1 => copy_action(&source.source[0])?,
                Some("bbsarc") if !source.source.is_empty() => NativeAction::BbsArc(ArchiveTree {
                    motionset_type: None,
                    entries: source
                        .source
                        .iter()
                        .map(bbs_arc_entry)
                        .collect::<Result<_, _>>()?,
                }),
                Some("copy") => {
                    return Err(ImportError::Manifest(
                        "A BBS ARC copy entry requires exactly one source file.".into(),
                    ));
                }
                Some("bbsarc") => {
                    return Err(ImportError::Manifest("A BBS ARC recipe is empty.".into()));
                }
                Some(method) => {
                    return Err(ImportError::UnsupportedMethod(format!("bbsarc/{method}")));
                }
                None => {
                    return Err(ImportError::Manifest(
                        "A BBS ARC entry requires a method.".into(),
                    ));
                }
            };
            Ok(ArchiveTreeEntry {
                selector: NativeSelector::Name(source.name.clone()),
                action,
            })
        }
        fn unique(tree: &ArchiveTree) -> Result<(), ImportError> {
            let mut selectors = BTreeSet::new();
            for entry in &tree.entries {
                if !selectors.insert(entry.selector.clone()) {
                    return Err(ImportError::Manifest(
                        "An archive recipe selects the same entry more than once.".into(),
                    ));
                }
                if let NativeAction::Archive(nested) | NativeAction::BbsArc(nested) = &entry.action
                {
                    unique(nested)?;
                }
            }
            Ok(())
        }

        let mut result = Vec::new();
        let mut targets = BTreeMap::<(Option<String>, String), String>::new();
        for (asset_index, asset) in self
            .assets
            .iter()
            .enumerate()
            .filter(|(_, asset)| asset.applies_to_pc())
        {
            let action = match asset.method.as_str() {
                "copy" if asset.source.len() == 1 => copy_action(&asset.source[0])?,
                "bar" | "binarc" if !asset.source.is_empty() => {
                    NativeAction::Archive(ArchiveTree {
                        motionset_type: asset.motionset_type,
                        entries: asset.source.iter().map(entry).collect::<Result<_, _>>()?,
                    })
                }
                "bbsarc" if !asset.source.is_empty() => NativeAction::BbsArc(ArchiveTree {
                    motionset_type: None,
                    entries: asset
                        .source
                        .iter()
                        .map(bbs_arc_entry)
                        .collect::<Result<_, _>>()?,
                }),
                "listpatch" => root_list_patch(asset)?,
                "synthpatch" => root_synthesis_patch(asset)?,
                "kh1ardresource" => kh1_ard_resource(asset)?,
                "bdscript" => NativeAction::BdScript(root_bd_script(asset)?),
                method @ ("imd" | "imgd" | "fac") => image_action(method, &asset.source)?,
                "imz" | "imgz" => imgz_action(&asset.source)?,
                "copy" => return Err(ImportError::InvalidSourceCount(asset.name.clone())),
                "bar" | "binarc" => {
                    return Err(ImportError::Manifest("An archive recipe is empty.".into()));
                }
                "bbsarc" => {
                    return Err(ImportError::Manifest("A BBS ARC recipe is empty.".into()));
                }
                method => return Err(ImportError::UnsupportedMethod(method.to_owned())),
            };
            if let NativeAction::Archive(tree) | NativeAction::BbsArc(tree) = &action {
                unique(tree)?;
            }
            for target in
                std::iter::once(&asset.name).chain(asset.multi.iter().map(|target| &target.name))
            {
                let key = (asset.package.clone(), target.to_ascii_lowercase());
                if let Some(previous) = targets.insert(key, target.clone()) {
                    if previous == *target {
                        continue;
                    }
                    return Err(ImportError::Manifest(format!(
                        "Duplicate or ambiguous target: {target}"
                    )));
                }
                result.push(NativeAsset {
                    target: target.clone(),
                    package: asset.package.clone(),
                    action: action.clone(),
                    target_is_optional: asset.required,
                    option_id: asset
                        .collection_optional
                        .then(|| format!("collection-option-{:05}", asset_index + 1)),
                    option_name: asset.collection_optional.then(|| {
                        if asset.name.len() <= 256 {
                            asset.name.clone()
                        } else {
                            format!("Optional asset {}", asset_index + 1)
                        }
                    }),
                });
            }
        }
        if result.is_empty() {
            return Err(ImportError::Manifest(
                "This mod.yml does not contain any assets for PC.".into(),
            ));
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_manifest_larger_than_the_old_one_mibibyte_limit() {
        let mut yaml = String::from("# ");
        yaml.push_str(&"x".repeat(2 * 1024 * 1024));
        yaml.push_str(
            "\ntitle: Synthetic\nassets:\n- name: example.bin\n  method: copy\n  source:\n  - name: source.bin\n",
        );
        assert!(yaml.len() > 1024 * 1024);
        assert!(parse(yaml.as_bytes()).is_ok());
    }

    #[test]
    fn rejects_a_manifest_above_the_bounded_parser_limit() {
        let bytes = vec![b'#'; MAX_MANIFEST_BYTES as usize + 1];
        assert!(matches!(parse(&bytes), Err(ImportError::ManifestTooLarge)));
    }

    #[test]
    fn index_only_localset_entry_is_preserved_as_a_native_recipe() {
        let manifest = parse(b"title: Synthetic\nassets:\n- name: table.bin\n  method: binarc\n  source:\n  - index: 4\n    type: list\n    method: listpatch\n    source:\n    - name: data/table.yml\n      type: localset\n").unwrap();
        assert_eq!(manifest.assets[0].source[0].index, Some(4));
        assert!(manifest.unsupported_methods().is_empty());
        let assets = manifest.native_assets().unwrap();
        let NativeAction::Archive(tree) = &assets[0].action else {
            panic!("expected archive tree");
        };
        assert!(matches!(
            &tree.entries[0],
            ArchiveTreeEntry {
                selector: NativeSelector::Position(4),
                action: NativeAction::ListPatch {
                    kind: NativeListPatchKind::LocalSet,
                    source
                }
            } if source == "data/table.yml"
        ));
    }

    #[test]
    fn expands_multi_and_normalizes_windows_paths_without_dropping_destinations() {
        let manifest = parse(b"title: Synthetic\nassets:\n- name: msg\\us\\a.bin\n  method: copy\n  multi:\n  - name: msg/fr/a.bin\n  - name: msg/us/a.bin\n  source:\n  - name: files\\data.bin\n").unwrap();
        let copies = manifest.native_assets().unwrap();
        assert_eq!(copies.len(), 2);
        assert_eq!(copies[0].target, "msg/us/a.bin");
        assert_eq!(copies[1].target, "msg/fr/a.bin");
        assert!(matches!(
            &copies[1].action,
            NativeAction::Copy(source) if source == "files/data.bin"
        ));
    }

    #[test]
    fn accepts_required_targets_and_safe_legacy_highdef_paths() {
        let manifest = parse(b"title: Synthetic\nassets:\n- name: remastered/example.bin\n  method: copy\n  required: true\n  source:\n  - name: files/data.bin\n    highdef: files/data-hd.bin\n").unwrap();
        assert_eq!(
            manifest.assets[0].source[0].highdef.as_deref(),
            Some("files/data-hd.bin")
        );
        let assets = manifest.native_assets().unwrap();
        assert!(assets[0].target_is_optional);
    }

    #[test]
    fn normalizes_declared_logo_and_rejects_unsafe_logo_paths() {
        let manifest = parse(b"title: Synthetic\nlogo: artwork\\custom.brand\nassets:\n- name: example.bin\n  method: copy\n  source:\n  - name: source.bin\n").unwrap();
        assert_eq!(manifest.logo.as_deref(), Some("artwork/custom.brand"));

        for logo in ["../icon.png", "/icon.png", "C:\\icon.png"] {
            let yaml = format!(
                "title: Synthetic\nlogo: '{logo}'\nassets:\n- name: example.bin\n  method: copy\n  source:\n  - name: source.bin\n"
            );
            assert!(parse(yaml.as_bytes()).is_err(), "accepted {logo}");
        }
    }

    #[test]
    fn accepts_known_specifications_and_rejects_future_versions() {
        for version in [0, 1] {
            let yaml = format!(
                "title: Synthetic\nspecifications: {version}\nassets:\n- name: example.bin\n  method: copy\n  source:\n  - name: source.bin\n"
            );
            assert_eq!(
                parse(yaml.as_bytes()).unwrap().specifications,
                Some(version)
            );
        }
        assert!(
            parse(b"title: Synthetic\nspecifications: 2\nassets:\n- name: example.bin\n  method: copy\n  source:\n  - name: source.bin\n").is_err()
        );
    }

    #[test]
    fn accepts_motion_set_metadata_only_on_bar_recipes() {
        for (value, expected) in [
            ("Player", LegacyMotionsetType::Player),
            ("raw", LegacyMotionsetType::Raw),
            ("0", LegacyMotionsetType::Default),
        ] {
            let yaml = format!(
                "title: Synthetic\nassets:\n- name: object.bar\n  method: binarc\n  motionsetType: {value}\n  source:\n  - name: data\n    type: Binary\n    method: copy\n    source:\n    - name: source.bin\n"
            );
            let manifest = parse(yaml.as_bytes()).unwrap();
            assert_eq!(manifest.assets[0].motionset_type, Some(expected));
            let assets = manifest.native_assets().unwrap();
            let NativeAction::Archive(tree) = &assets[0].action else {
                panic!("expected BAR recipe");
            };
            assert_eq!(tree.motionset_type, Some(expected));
        }

        let nested = parse(
            b"title: Synthetic\nassets:\n- name: outer.bar\n  method: binarc\n  source:\n  - name: nest\n    type: Binary\n    method: binarc\n    motionsetType: Raw\n    source:\n    - name: data\n      type: Binary\n      method: copy\n      source:\n      - name: source.bin\n",
        )
        .unwrap()
        .native_assets()
        .unwrap();
        let NativeAction::Archive(outer) = &nested[0].action else {
            panic!("expected outer BAR recipe");
        };
        let NativeAction::Archive(inner) = &outer.entries[0].action else {
            panic!("expected nested BAR recipe");
        };
        assert_eq!(inner.motionset_type, Some(LegacyMotionsetType::Raw));

        for declaration in [
            "- name: example.bin\n  method: copy\n  motionsetType: Player\n  source:\n  - name: source.bin\n",
            "- name: example.bin\n  method: copy\n  source:\n  - name: source.bin\n    motionsetType: Player\n",
            "- name: object.bar\n  method: binarc\n  motionsetType: 3\n  source:\n  - name: data\n    type: Binary\n    method: copy\n    source:\n    - name: source.bin\n",
        ] {
            let yaml = format!("title: Synthetic\nassets:\n{declaration}");
            assert!(parse(yaml.as_bytes()).is_err(), "accepted {declaration}");
        }
    }

    #[test]
    fn parses_collection_scope_as_typed_metadata() {
        let manifest = parse(b"title: Synthetic\nisCollection: true\ncollectionGames: [kh1, kh2]\nassets:\n- name: scripts/test.lua\n  method: copy\n  game: kh1\n  collectionOptional: true\n  source:\n  - name: files/test.lua\n").unwrap();
        assert!(manifest.is_collection);
        assert_eq!(manifest.collection_games, ["kh1", "kh2"]);
        assert_eq!(manifest.assets[0].game.as_deref(), Some("kh1"));
        assert!(manifest.assets[0].collection_optional);
        assert!(manifest.assets[0].extra.is_empty());
    }

    #[test]
    fn rejects_unsafe_legacy_highdef_paths() {
        assert!(parse(b"title: Synthetic\nassets:\n- name: example.bin\n  method: copy\n  source:\n  - name: files/data.bin\n    highdef: ../outside.bin\n").is_err());
    }

    #[test]
    fn refuses_missing_leaf_paths_and_traversal_in_every_position() {
        for source in [
            "index: 4",
            "name: ..\\secret",
            "name: /absolute",
            "name: C:\\secret",
        ] {
            let yaml = format!(
                "title: Synthetic\nassets:\n- name: data.bin\n  method: copy\n  source:\n  - {source}\n"
            );
            assert!(parse(yaml.as_bytes()).is_err(), "{source}");
        }
        assert!(parse(b"title: Synthetic\nassets:\n- name: data.bin\n  method: copy\n  multi:\n  - name: ..\\outside.bin\n  source:\n  - name: safe.bin\n").is_err());
    }

    #[test]
    fn never_treats_nested_copy_as_a_file_or_ignores_unsupported_options() {
        let yaml = "title: Synthetic\nassets:\n- name: data.bin\n  method: copy\n  unknownBehavior: true\n  source:\n  - name: source.bin\n";
        assert!(parse(yaml.as_bytes()).unwrap().native_assets().is_err());
        let manifest = parse(b"title: Synthetic\nassets:\n- name: data.bin\n  method: copy\n  source:\n  - name: sub\n    method: copy\n    source:\n    - name: input.bin\n").unwrap();
        assert!(manifest.native_assets().is_err());
    }

    #[test]
    fn selects_only_pc_assets_and_normalizes_the_public_platform_values() {
        let manifest = parse(
            b"title: Synthetic\nassets:\n- name: default.bin\n  method: copy\n  source:\n  - name: default-source.bin\n- name: both.bin\n  method: copy\n  platform: both\n  source:\n  - name: both-source.bin\n- name: empty.bin\n  method: copy\n  platform: \"\"\n  source:\n  - name: empty-source.bin\n- name: pc.bin\n  method: copy\n  platform: PC\n  source:\n  - name: pc-source.bin\n- name: ignored.bin\n  method: future-ps2-recipe\n  platform: ps2\n  source:\n  - name: absent-source.bin\n",
        )
        .unwrap();
        assert_eq!(
            manifest.target_paths(),
            ["default.bin", "both.bin", "empty.bin", "pc.bin"]
        );
        assert!(manifest.unsupported_methods().is_empty());
        assert!(manifest.copy_blockers().is_empty());
        assert_eq!(manifest.native_assets().unwrap().len(), 4);

        let ps2_only = parse(
            b"title: Synthetic\nassets:\n- name: ignored.bin\n  method: copy\n  platform: ps2\n  source:\n  - name: ignored-source.bin\n",
        )
        .unwrap();
        assert!(matches!(
            ps2_only.native_assets(),
            Err(ImportError::Manifest(message))
                if message == "This mod.yml does not contain any assets for PC."
        ));

        assert!(parse(
            b"title: Synthetic\nassets:\n- name: invalid.bin\n  method: copy\n  platform: console\n  source:\n  - name: source.bin\n"
        )
        .is_err());
    }

    #[test]
    fn preserves_valid_package_routing_and_rejects_unsafe_identifiers() {
        let manifest = parse(b"title: Synthetic\nassets:\n- name: data.bin\n  package: KH2_FIFTH\n  method: copy\n  source:\n  - name: source.bin\n").unwrap();
        let assets = manifest.native_assets().unwrap();
        assert_eq!(assets[0].package.as_deref(), Some("kh2_fifth"));

        for package in ["", "../kh2_fifth", "kh2/fifth", "kh2 fifth"] {
            let yaml = format!(
                "title: Synthetic\nassets:\n- name: data.bin\n  package: '{package}'\n  method: copy\n  source:\n  - name: source.bin\n"
            );
            assert!(parse(yaml.as_bytes()).is_err(), "{package}");
        }
    }

    #[test]
    fn bounds_yaml_tree_depth() {
        let yaml = format!(
            "title: Synthetic\nassets: {}0{}",
            "[".repeat(34),
            "]".repeat(34)
        );
        assert!(parse(yaml.as_bytes()).is_err());
    }

    #[test]
    fn translates_indexed_archive_copy_to_a_native_tree() {
        let manifest = parse(b"title: Synthetic\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - index: 2\n    method: copy\n    source:\n    - name: files/replacement.bin\n").unwrap();
        let assets = manifest.native_assets().unwrap();
        let NativeAction::Archive(tree) = &assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(tree.entries[0].selector, NativeSelector::Position(2));
        assert!(matches!(
            &tree.entries[0].action,
            NativeAction::Copy(path) if path == "files/replacement.bin"
        ));
    }

    #[test]
    fn translates_an_omitted_archive_selector_to_position_zero() {
        let manifest = parse(b"title: Synthetic\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - method: copy\n    source:\n    - name: files/replacement.bin\n").unwrap();
        let assets = manifest.native_assets().unwrap();
        let NativeAction::Archive(tree) = &assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(tree.entries[0].selector, NativeSelector::Position(0));
        assert!(matches!(
            &tree.entries[0].action,
            NativeAction::Copy(path) if path == "files/replacement.bin"
        ));
    }

    #[test]
    fn archive_translation_maps_documented_symbolic_types_and_rejects_duplicates() {
        let symbolic = parse(b"title: Synthetic\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: item\n    type: list\n    method: copy\n    source:\n    - name: files/replacement.bin\n").unwrap();
        let assets = symbolic.native_assets().unwrap();
        let NativeAction::Archive(tree) = &assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(
            tree.entries[0].selector,
            NativeSelector::Named {
                kind: 2,
                name: "item".into()
            }
        );
        let duplicate = parse(b"title: Synthetic\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - index: 1\n    method: copy\n    source:\n    - name: files/a.bin\n  - index: 1\n    method: copy\n    source:\n    - name: files/b.bin\n").unwrap();
        assert!(duplicate.native_assets().is_err());
    }

    #[test]
    fn archive_translation_maps_documented_opaque_types() {
        for (symbolic, expected) in [
            ("Dummy", 0),
            ("Binary", 1),
            ("List", 2),
            ("Bdx", 3),
            ("Model", 4),
            ("DrawOctalTree", 5),
            ("CollisionOctalTree", 6),
            ("ModelTexture", 7),
            ("Dpx", 8),
            ("Motion", 9),
            ("Tim2", 10),
            ("CameraOctalTree", 11),
            ("AreaDataSpawn", 12),
            ("AreaDataScript", 13),
            ("FogColor", 14),
            ("ColorOctalTree", 15),
            ("MotionTriggers", 16),
            ("Anb", 17),
            ("Pax", 18),
            ("MapCollision2", 19),
            ("Motionset", 20),
            ("BgObjPlacement", 21),
            ("Event", 22),
            ("ModelCollision", 23),
            ("imgd", 24),
            ("seqd", 25),
            ("Layout", 28),
            ("imgz", 29),
            ("AnimationMap", 30),
            ("Seb", 31),
            ("Wd", 32),
            ("Unknown33", 33),
            ("IopVoice", 34),
            ("RawBitmap", 36),
            ("MemoryCard", 37),
            ("WrappedCollisionData", 38),
            ("Unknown39", 39),
            ("Unknown40", 40),
            ("Unknown41", 41),
            ("Minigame", 42),
            ("JimiData", 43),
            ("Progress", 44),
            ("Synthesis", 45),
            ("BarUnknown", 46),
            ("Vibration", 47),
            ("Vag", 48),
        ] {
            let yaml = format!(
                "title: Synthetic\nassets:\n- name: data/example.bar\n  method: binarc\n  source:\n  - name: test\n    type: {symbolic}\n    method: copy\n    source:\n    - name: files/replacement.bin\n"
            );
            let assets = parse(yaml.as_bytes()).unwrap().native_assets().unwrap();
            let NativeAction::Archive(tree) = &assets[0].action else {
                panic!("expected archive tree");
            };
            assert_eq!(
                tree.entries[0].selector,
                NativeSelector::Named {
                    kind: expected,
                    name: "test".into()
                }
            );
        }
    }

    #[test]
    fn copy_leaf_accepts_inert_legacy_type_metadata() {
        let manifest = parse(
            b"title: Synthetic\nassets:\n- name: system.bin\n  method: binarc\n  source:\n  - name: memt\n    type: List\n    method: copy\n    source:\n    - name: data/MEMT\n      type: memt\n",
        )
        .unwrap();
        let assets = manifest.native_assets().unwrap();
        let NativeAction::Archive(tree) = &assets[0].action else {
            panic!("expected archive tree");
        };
        assert!(matches!(
            &tree.entries[0].action,
            NativeAction::Copy(source) if source == "data/MEMT"
        ));
    }

    #[test]
    fn translates_supported_list_patches_and_rejects_other_table_types() {
        let supported = parse(b"title: Synthetic\nassets:\n- name: system.bin\n  method: binarc\n  source:\n  - name: trsr\n    type: List\n    method: listpatch\n    source:\n    - name: data/treasures.yml\n      type: trsr\n").unwrap();
        let assets = supported.native_assets().unwrap();
        let NativeAction::Archive(tree) = &assets[0].action else {
            panic!("expected archive tree");
        };
        assert!(matches!(
            &tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::Treasure,
                source
            } if source == "data/treasures.yml"
        ));

        let localset = parse(b"title: Synthetic\nassets:\n- name: 07localset.bin\n  method: binarc\n  source:\n  - index: 4\n    type: List\n    method: listpatch\n    source:\n    - name: data/localset.yml\n      type: localset\n").unwrap();
        let localset_assets = localset.native_assets().unwrap();
        let NativeAction::Archive(localset_tree) = &localset_assets[0].action else {
            panic!("expected archive tree");
        };
        assert!(matches!(
            &localset_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::LocalSet,
                source
            } if source == "data/localset.yml"
        ));

        let skeleton = parse(b"title: Synthetic\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: sklt\n    type: List\n    method: listpatch\n    source:\n    - name: data/skeleton.yml\n      type: sklt\n").unwrap();
        let skeleton_assets = skeleton.native_assets().unwrap();
        let NativeAction::Archive(skeleton_tree) = &skeleton_assets[0].action else {
            panic!("expected archive tree");
        };
        assert!(matches!(
            &skeleton_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::Skeleton,
                source
            } if source == "data/skeleton.yml"
        ));

        let went = parse(b"title: Synthetic\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: went\n    type: List\n    method: listpatch\n    source:\n    - name: data/went.yml\n      type: went\n").unwrap();
        let went_assets = went.native_assets().unwrap();
        let NativeAction::Archive(went_tree) = &went_assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(
            went_tree.entries[0].selector,
            NativeSelector::Named {
                kind: 2,
                name: "went".into()
            }
        );
        assert!(matches!(
            &went_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::Went,
                source
            } if source == "data/went.yml"
        ));

        let member = parse(b"title: Synthetic\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: memt\n    type: List\n    method: listpatch\n    source:\n    - name: data/member.yml\n      type: memt\n").unwrap();
        let member_assets = member.native_assets().unwrap();
        let NativeAction::Archive(member_tree) = &member_assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(
            member_tree.entries[0].selector,
            NativeSelector::Named {
                kind: 2,
                name: "memt".into()
            }
        );
        assert!(matches!(
            &member_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::Member,
                source
            } if source == "data/member.yml"
        ));

        let area_info = parse(b"title: Synthetic\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: arif\n    type: List\n    method: listpatch\n    source:\n    - name: data/arif.yml\n      type: arif\n").unwrap();
        let area_info_assets = area_info.native_assets().unwrap();
        let NativeAction::Archive(area_info_tree) = &area_info_assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(
            area_info_tree.entries[0].selector,
            NativeSelector::Named {
                kind: 2,
                name: "arif".into()
            }
        );
        assert!(matches!(
            &area_info_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::AreaInfo,
                source
            } if source == "data/arif.yml"
        ));

        let item = parse(b"title: Synthetic\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: item\n    type: List\n    method: listpatch\n    source:\n    - name: data/items.yml\n      type: item\n").unwrap();
        let item_assets = item.native_assets().unwrap();
        let NativeAction::Archive(item_tree) = &item_assets[0].action else {
            panic!("expected archive tree");
        };
        assert!(matches!(
            &item_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::Item,
                source
            } if source == "data/items.yml"
        ));

        let libretto = parse(b"title: Synthetic\nassets:\n- name: libretto-hb.bar\n  method: binarc\n  source:\n  - name: hb\n    type: List\n    method: listpatch\n    source:\n    - name: data/libretto.yml\n      type: libretto\n").unwrap();
        let libretto_assets = libretto.native_assets().unwrap();
        let NativeAction::Archive(libretto_tree) = &libretto_assets[0].action else {
            panic!("expected archive tree");
        };
        assert!(matches!(
            &libretto_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::Libretto,
                source
            } if source == "data/libretto.yml"
        ));

        let unsupported = parse(b"title: Synthetic\nassets:\n- name: system.bin\n  method: binarc\n  source:\n  - name: othr\n    type: List\n    method: listpatch\n    source:\n    - name: data/other.yml\n      type: unknown_table\n").unwrap();
        assert!(matches!(
            unsupported.native_assets(),
            Err(ImportError::UnsupportedMethod(method)) if method == "listpatch/unknown_table"
        ));

        let prize = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: przt\n    type: List\n    method: listpatch\n    source:\n    - name: data/prizes.yml\n      type: przt\n").unwrap();
        let prize_assets = prize.native_assets().unwrap();
        let NativeAction::Archive(prize_tree) = &prize_assets[0].action else {
            panic!("expected archive tree");
        };
        assert!(matches!(
            &prize_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::Prize,
                source
            } if source == "data/prizes.yml"
        ));

        let battle_level = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: btlv\n    type: List\n    method: listpatch\n    source:\n    - name: data/battle-levels.yml\n      type: btlv\n").unwrap();
        let battle_level_assets = battle_level.native_assets().unwrap();
        let NativeAction::Archive(battle_level_tree) = &battle_level_assets[0].action else {
            panic!("expected archive tree");
        };
        assert!(matches!(
            &battle_level_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::BattleLevel,
                source
            } if source == "data/battle-levels.yml"
        ));

        let magic = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: magc\n    type: List\n    method: listpatch\n    source:\n    - name: data/magic.yml\n      type: magc\n").unwrap();
        let magic_assets = magic.native_assets().unwrap();
        let NativeAction::Archive(magic_tree) = &magic_assets[0].action else {
            panic!("expected archive tree");
        };
        assert!(matches!(
            &magic_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::Magic,
                source
            } if source == "data/magic.yml"
        ));

        let limit = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: limt\n    type: List\n    method: listpatch\n    source:\n    - name: data/limits.yml\n      type: limt\n").unwrap();
        let limit_assets = limit.native_assets().unwrap();
        let NativeAction::Archive(limit_tree) = &limit_assets[0].action else {
            panic!("expected archive tree");
        };
        assert!(matches!(
            &limit_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::Limit,
                source
            } if source == "data/limits.yml"
        ));

        let voice = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: vtbl\n    type: List\n    method: listpatch\n    source:\n    - name: data/voices.yml\n      type: vtbl\n").unwrap();
        let voice_assets = voice.native_assets().unwrap();
        let NativeAction::Archive(voice_tree) = &voice_assets[0].action else {
            panic!("expected archive tree");
        };
        assert!(matches!(
            &voice_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::Voice,
                source
            } if source == "data/voices.yml"
        ));

        let enemy = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: enmp\n    type: List\n    method: listpatch\n    source:\n    - name: data/enemies.yml\n      type: enmp\n").unwrap();
        let enemy_assets = enemy.native_assets().unwrap();
        let NativeAction::Archive(enemy_tree) = &enemy_assets[0].action else {
            panic!("expected archive tree");
        };
        assert!(matches!(
            &enemy_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::EnemyParams,
                source
            } if source == "data/enemies.yml"
        ));

        let attack = parse(b"title: Synthetic\nassets:\n- name: 00battle.bin\n  method: binarc\n  source:\n  - name: atkp\n    type: List\n    method: listpatch\n    source:\n    - name: data/attacks.yml\n      type: atkp\n").unwrap();
        let attack_assets = attack.native_assets().unwrap();
        let NativeAction::Archive(attack_tree) = &attack_assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(
            attack_tree.entries[0].selector,
            NativeSelector::Named {
                kind: 2,
                name: "atkp".into()
            }
        );
        assert!(matches!(
            &attack_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::AttackParams,
                source
            } if source == "data/attacks.yml"
        ));

        let sound_info = parse(b"title: Synthetic\nassets:\n- name: 12soundinfo.bar\n  method: binarc\n  source:\n  - name: zz\n    type: List\n    method: listpatch\n    source:\n    - name: data/sound.yml\n      type: soundinfo\n").unwrap();
        let sound_assets = sound_info.native_assets().unwrap();
        let NativeAction::Archive(sound_tree) = &sound_assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(
            sound_tree.entries[0].selector,
            NativeSelector::Named {
                kind: 2,
                name: "zz".into()
            }
        );
        assert!(matches!(
            &sound_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::SoundInfo,
                source
            } if source == "data/sound.yml"
        ));

        let system = parse(b"title: Synthetic\nassets:\n- name: 03system.bin\n  method: binarc\n  source:\n  - name: pref\n    type: Binary\n    method: binarc\n    source:\n    - name: sstm\n      type: List\n      method: listpatch\n      source:\n      - name: data/system.yml\n        type: sstm\n").unwrap();
        let system_assets = system.native_assets().unwrap();
        let NativeAction::Archive(system_tree) = &system_assets[0].action else {
            panic!("expected outer archive tree");
        };
        assert_eq!(
            system_tree.entries[0].selector,
            NativeSelector::Named {
                kind: 1,
                name: "pref".into()
            }
        );
        let NativeAction::Archive(preference_tree) = &system_tree.entries[0].action else {
            panic!("expected preference archive tree");
        };
        assert!(matches!(
            &preference_tree.entries[0].action,
            NativeAction::ListPatch {
                kind: NativeListPatchKind::SystemParams,
                source
            } if source == "data/system.yml"
        ));
    }

    #[test]
    fn rejects_nested_only_tables_as_root_list_patches() {
        let manifest = parse(
            b"title: Synthetic\nassets:\n- name: msg/us/place.bin\n  method: listpatch\n  source:\n  - name: data/place.yml\n    type: place\n",
        )
        .unwrap();
        assert!(matches!(
            manifest.native_assets(),
            Err(ImportError::UnsupportedMethod(method)) if method == "root-listpatch/place"
        ));
    }

    #[test]
    fn translates_kh2_message_patch_with_an_explicit_language() {
        let manifest = parse(b"title: Synthetic\nassets:\n- name: msg/us/sys.bar\n  method: binarc\n  source:\n  - name: sys\n    type: list\n    method: kh2msg\n    source:\n    - name: data/messages.yml\n      language: en\n").unwrap();
        assert!(manifest.unsupported_methods().is_empty());
        let assets = manifest.native_assets().unwrap();
        let NativeAction::Archive(tree) = &assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(
            tree.entries[0].selector,
            NativeSelector::Named {
                kind: 2,
                name: "sys".into()
            }
        );
        assert!(matches!(
            &tree.entries[0].action,
            NativeAction::MessagePatch {
                language: NativeMessageLanguage::En,
                source
            } if source == "data/messages.yml"
        ));

        for language in ["", "unknown"] {
            let field = if language.is_empty() {
                String::new()
            } else {
                format!("      language: {language}\n")
            };
            let yaml = format!(
                "title: Synthetic\nassets:\n- name: msg/us/sys.bar\n  method: binarc\n  source:\n  - name: sys\n    type: list\n    method: kh2msg\n    source:\n    - name: data/messages.yml\n{field}"
            );
            assert!(parse(yaml.as_bytes()).unwrap().native_assets().is_err());
        }
    }

    #[test]
    fn translates_spawnpoint_recipe_and_rejects_wrong_entry_type() {
        let supported = parse(
            b"title: Synthetic\nassets:\n- name: ard/wi03.ard\n  method: binarc\n  source:\n  - name: b_40\n    type: AreaDataSpawn\n    method: spawnpoint\n    source:\n    - name: data/b_40.yml\n",
        )
        .unwrap();
        assert!(supported.unsupported_methods().is_empty());
        let assets = supported.native_assets().unwrap();
        let NativeAction::Archive(tree) = &assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(
            tree.entries[0].selector,
            NativeSelector::Named {
                kind: 12,
                name: "b_40".into()
            }
        );
        assert!(matches!(
            &tree.entries[0].action,
            NativeAction::SpawnPoint { source } if source == "data/b_40.yml"
        ));

        let wrong = parse(
            b"title: Synthetic\nassets:\n- name: ard/wi03.ard\n  method: binarc\n  source:\n  - name: b_40\n    type: Binary\n    method: spawnpoint\n    source:\n    - name: data/b_40.yml\n",
        )
        .unwrap();
        assert!(wrong.native_assets().is_err());
    }

    #[test]
    fn translates_ordered_area_data_script_sources() {
        let manifest = parse(
            b"title: Synthetic\nassets:\n- name: ard/us/hb01.ard\n  method: binarc\n  source:\n  - name: evt\n    type: AreaDataScript\n    method: areadatascript\n    source:\n    - name: scripts/base.asm\n    - name: scripts/override.yml\n",
        )
        .unwrap();
        assert!(manifest.unsupported_methods().is_empty());
        let assets = manifest.native_assets().unwrap();
        let NativeAction::Archive(tree) = &assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(
            tree.entries[0].selector,
            NativeSelector::Named {
                kind: 13,
                name: "evt".into()
            }
        );
        assert!(matches!(
            &tree.entries[0].action,
            NativeAction::AreaDataScript { sources }
                if sources == &["scripts/base.asm", "scripts/override.yml"]
        ));
    }

    #[test]
    fn translates_ordered_synthesis_sources_and_rejects_mismatches() {
        let manifest = parse(
            b"title: Synthetic\nassets:\n- name: mixdata.bar\n  method: binarc\n  source:\n  - name: reci\n    type: Synthesis\n    method: synthpatch\n    source:\n    - name: synthesis/base.yml\n      type: recipe\n    - name: synthesis/override.yml\n      type: recipe\n",
        )
        .unwrap();
        assert!(manifest.unsupported_methods().is_empty());
        let assets = manifest.native_assets().unwrap();
        let NativeAction::Archive(tree) = &assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(
            tree.entries[0].selector,
            NativeSelector::Named {
                kind: 45,
                name: "reci".into()
            }
        );
        assert!(matches!(
            &tree.entries[0].action,
            NativeAction::SynthesisPatch {
                kind: NativeSynthesisPatchKind::Recipe,
                sources
            } if sources == &["synthesis/base.yml", "synthesis/override.yml"]
        ));

        for invalid in [
            b"title: Synthetic\nassets:\n- name: mixdata.bar\n  method: binarc\n  source:\n  - name: reci\n    type: List\n    method: synthpatch\n    source:\n    - name: synthesis/base.yml\n      type: recipe\n".as_slice(),
            b"title: Synthetic\nassets:\n- name: mixdata.bar\n  method: binarc\n  source:\n  - name: cond\n    type: Synthesis\n    method: synthpatch\n    source:\n    - name: synthesis/base.yml\n      type: recipe\n".as_slice(),
            b"title: Synthetic\nassets:\n- name: mixdata.bar\n  method: binarc\n  source:\n  - name: other\n    type: Synthesis\n    method: synthpatch\n    source:\n    - name: synthesis/base.yml\n      type: recipe\n".as_slice(),
        ] {
            assert!(parse(invalid).unwrap().native_assets().is_err());
        }
    }

    #[test]
    fn translates_root_synthesis_sources_and_accepts_public_root_metadata() {
        let manifest = parse(
            b"title: Synthetic\nassets:\n- name: synthesis.bin\n  method: synthpatch\n  language: en\n  isSwizzled: false\n  index: 0\n  source:\n  - name: synthesis/base.yml\n    type: recipe\n  - name: synthesis/override.yml\n    type: recipe\n",
        )
        .unwrap();
        assert!(manifest.unsupported_methods().is_empty());
        assert!(manifest.copy_blockers().is_empty());
        let assets = manifest.native_assets().unwrap();
        assert!(matches!(
            &assets[0].action,
            NativeAction::SynthesisPatch {
                kind: NativeSynthesisPatchKind::Recipe,
                sources
            } if sources == &["synthesis/base.yml", "synthesis/override.yml"]
        ));

        let mixed = parse(
            b"title: Synthetic\nassets:\n- name: synthesis.bin\n  method: synthpatch\n  source:\n  - name: synthesis/recipe.yml\n    type: recipe\n  - name: synthesis/level.yml\n    type: level\n",
        )
        .unwrap();
        assert!(mixed.native_assets().is_err());
    }

    #[test]
    fn translates_ordered_kh1_ard_resources_and_bar_alias() {
        let manifest = parse(
            b"title: Synthetic\nassets:\n- name: room.ard\n  method: kh1ardresource\n  source:\n  - name: data/z-first.yml\n  - name: data/a-second.yml\n- name: archive.bin\n  method: bar\n  source:\n  - name: data\n    type: Binary\n    method: copy\n    source:\n    - name: data/replacement.bin\n",
        )
        .unwrap();
        assert!(manifest.unsupported_methods().is_empty());
        let assets = manifest.native_assets().unwrap();
        assert!(matches!(
            &assets[0].action,
            NativeAction::Kh1ArdResource { sources }
                if sources == &["data/z-first.yml", "data/a-second.yml"]
        ));
        assert!(matches!(&assets[1].action, NativeAction::Archive(_)));

        for invalid in [
            b"title: Synthetic\nassets:\n- name: room.ard\n  method: kh1ardresource\n  source: []\n".as_slice(),
            b"title: Synthetic\nassets:\n- name: room.ard\n  method: kh1ardresource\n  source:\n  - name: data/edit.yml\n    type: list\n",
            b"title: Synthetic\nassets:\n- name: room.ard\n  method: kh1ardresource\n  source:\n  - name: data/edit.yml\n    method: copy\n",
        ] {
            assert!(parse(invalid)
                .and_then(|manifest| manifest.native_assets())
                .is_err());
        }
    }

    #[test]
    fn translates_bdscript_at_archive_and_root_scope() {
        let manifest = parse(
            b"title: Synthetic\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: test\n    type: Bdx\n    method: bdscript\n    source:\n    - name: scripts/test.bdscript\n- name: scripts/direct.bdx\n  method: bdscript\n  source:\n  - name: scripts/direct.bdscript\n",
        )
        .unwrap();
        assert!(manifest.unsupported_methods().is_empty());
        let assets = manifest.native_assets().unwrap();
        let NativeAction::Archive(tree) = &assets[0].action else {
            panic!("expected archive tree");
        };
        assert_eq!(
            tree.entries[0].selector,
            NativeSelector::Named {
                kind: 3,
                name: "test".into()
            }
        );
        assert!(matches!(
            &tree.entries[0].action,
            NativeAction::BdScript(source) if source == "scripts/test.bdscript"
        ));
        assert!(matches!(
            &assets[1].action,
            NativeAction::BdScript(source) if source == "scripts/direct.bdscript"
        ));

        for invalid in [
            b"title: Synthetic\nassets:\n- name: obj/example.bar\n  method: binarc\n  source:\n  - name: test\n    type: Binary\n    method: bdscript\n    source:\n    - name: scripts/test.bdscript\n".as_slice(),
            b"title: Synthetic\nassets:\n- name: scripts/direct.bdx\n  method: bdscript\n  source: []\n",
        ] {
            assert!(parse(invalid)
                .and_then(|manifest| manifest.native_assets())
                .is_err());
        }
    }

    #[test]
    fn translates_imgd_and_fac_recipes_with_swizzle_metadata() {
        let manifest = parse(
            b"title: Synthetic\nassets:\n- name: image/example.imd\n  method: imgd\n  source:\n  - name: images/example.png\n    highdef: images/example-hd.png\n    isSwizzled: true\n- name: image/group.fac\n  method: fac\n  source:\n  - name: images/first.png\n  - name: images/second.imd\n",
        )
        .unwrap();
        assert!(manifest.unsupported_methods().is_empty());
        let assets = manifest.native_assets().unwrap();
        assert!(matches!(
            &assets[0].action,
            NativeAction::Imgd(NativeImageSource { path, swizzled })
                if path == "images/example-hd.png" && *swizzled
        ));
        assert!(matches!(
            &assets[1].action,
            NativeAction::Fac(images)
                if images.len() == 2
                    && images[0].path == "images/first.png"
                    && images[1].path == "images/second.imd"
        ));

        for invalid in [
            b"title: Synthetic\nassets:\n- name: image.imd\n  method: imgd\n  source: []\n".as_slice(),
            b"title: Synthetic\nassets:\n- name: image.fac\n  method: fac\n  source:\n  - name: image.png\n    language: en\n",
        ] {
            assert!(parse(invalid)
                .and_then(|manifest| manifest.native_assets())
                .is_err());
        }
    }

    #[test]
    fn imgz_zero_and_omitted_indices_continue_the_source_cursor() {
        let manifest = parse(
            b"title: Synthetic\nassets:\n- name: image/example.imz\n  method: imgz\n  source:\n  - name: images/first.png\n  - name: images/second.png\n    highdef: images/second-hd.png\n    index: 0\n  - name: images/fifth.png\n    index: 4\n  - name: images/sixth.png\n",
        )
        .unwrap();
        let assets = manifest.native_assets().unwrap();
        let NativeAction::Imgz(images) = &assets[0].action else {
            panic!("expected IMGZ recipe");
        };
        assert_eq!(
            images.iter().map(|image| image.index).collect::<Vec<_>>(),
            [0, 1, 4, 5]
        );
        assert_eq!(images[1].image.path, "images/second-hd.png");
    }
}
