//! Declarative recipe inspection. Parsing a recipe does not imply we can build it.
use super::{ImportError, MAX_ASSETS, MAX_MANIFEST_BYTES, safe_virtual_path, validate_text};
use serde::Deserialize;
use serde_yaml_ng::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OpenKhManifest {
    pub title: String,
    #[serde(default)]
    pub original_author: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub game: Option<String>,
    #[serde(default)]
    pub dependencies: Option<Value>,
    pub assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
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
    // Type is metadata on top-level copy operations, not a transformation.
    #[serde(default, rename = "type")]
    pub _kind: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Destination {
    pub name: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Deserialize)]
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
    pub _kind: Option<String>,
    #[serde(default)]
    pub _language: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

pub(super) struct CopyAsset {
    pub target: String,
    pub source: String,
}

pub(super) fn parse(bytes: &[u8]) -> Result<OpenKhManifest, ImportError> {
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
                return Err(ImportError::Manifest("etiquetas YAML no admitidas".into()));
            }
            _ => (),
        }
        Ok(())
    }
    budget(&value, 0, &mut 500_000)?;
    let mut manifest: OpenKhManifest = serde_yaml_ng::from_value(value)
        .map_err(|error| ImportError::Manifest(error.to_string()))?;
    validate_text("title", &manifest.title)?;
    if manifest.assets.is_empty() || manifest.assets.len() > MAX_ASSETS {
        return Err(ImportError::TooLarge);
    }
    let mut targets = 0;
    for asset in &mut manifest.assets {
        asset.name = normalize_path(&asset.name)?;
        validate_text("method", &asset.method)?;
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
    }
    Ok(manifest)
}

fn normalize_path(path: &str) -> Result<String, ImportError> {
    let path = path.replace('\\', "/");
    safe_virtual_path(&path)?;
    Ok(path)
}

fn normalize_source(source: &mut Source) -> Result<(), ImportError> {
    if let Some(method) = &source.method {
        validate_text("method", method)?;
        if source.name.is_empty() && source.index.is_none() {
            return Err(ImportError::Manifest(
                "una entrada de contenedor requiere name o index".into(),
            ));
        }
        if source.source.is_empty() {
            return Err(ImportError::Manifest(
                "una transformación requiere source".into(),
            ));
        }
    } else if source.name.is_empty() || source.index.is_some() || !source.source.is_empty() {
        return Err(ImportError::Manifest(
            "un archivo source requiere name y no admite index ni source anidado sin method".into(),
        ));
    }
    if !source.name.is_empty() {
        source.name = normalize_path(&source.name)?;
    }
    for child in &mut source.source {
        normalize_source(child)?;
    }
    Ok(())
}

impl OpenKhManifest {
    pub fn target_paths(&self) -> Vec<String> {
        self.assets
            .iter()
            .flat_map(|asset| {
                std::iter::once(asset.name.clone())
                    .chain(asset.multi.iter().map(|target| target.name.clone()))
            })
            .collect()
    }

    pub fn unsupported_methods(&self) -> BTreeSet<String> {
        fn walk(source: &Source, result: &mut BTreeSet<String>) {
            if let Some(method) = &source.method
                && method != "copy"
            {
                result.insert(method.clone());
            }
            for child in &source.source {
                walk(child, result);
            }
        }
        let mut result = BTreeSet::new();
        for asset in &self.assets {
            if asset.method != "copy" {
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
        for asset in &self.assets {
            if asset
                .package
                .as_ref()
                .is_some_and(|value| !value.is_empty())
            {
                issues.insert("Este mod selecciona paquetes del juego; el adaptador de paquetes PC todavía no está disponible.".to_owned());
            }
            if asset
                .platform
                .as_ref()
                .is_some_and(|value| !value.eq_ignore_ascii_case("pc"))
            {
                issues.insert("Este mod declara plataformas que el importador PC todavía no puede seleccionar.".to_owned());
            }
            if !asset.extra.is_empty() || asset.multi.iter().any(|target| !target.extra.is_empty())
            {
                issues.insert(
                    "El mod declara opciones de recursos todavía no compatibles.".to_owned(),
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
                    }))
            {
                issues.insert(
                    "Una copia requiere un único archivo source, sin transformaciones anidadas."
                        .to_owned(),
                );
            }
        }
        issues.into_iter().collect()
    }

    pub fn copies(&self) -> Result<Vec<CopyAsset>, ImportError> {
        if let Some(method) = self.unsupported_methods().into_iter().next() {
            return Err(ImportError::UnsupportedMethod(method));
        }
        if let Some(blocker) = self.copy_blockers().into_iter().next() {
            return Err(ImportError::Manifest(blocker));
        }
        let mut result = Vec::new();
        let mut targets = BTreeMap::<String, (String, String)>::new();
        for asset in &self.assets {
            let source = &asset.source[0].name;
            for target in
                std::iter::once(&asset.name).chain(asset.multi.iter().map(|target| &target.name))
            {
                let key = target.to_ascii_lowercase();
                if let Some((previous_target, previous_source)) = targets.get(&key) {
                    if previous_target == target && previous_source == source {
                        continue;
                    }
                    return Err(ImportError::Manifest(format!(
                        "destino duplicado o ambiguo: {target}"
                    )));
                }
                targets.insert(key, (target.clone(), source.clone()));
                result.push(CopyAsset {
                    target: target.clone(),
                    source: source.clone(),
                });
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_only_nested_entry_is_not_a_missing_file_name() {
        let manifest = parse(b"title: Synthetic\nassets:\n- name: table.bin\n  method: binarc\n  source:\n  - index: 4\n    type: list\n    method: listpatch\n    source:\n    - name: data/table.yml\n      type: localset\n").unwrap();
        assert_eq!(manifest.assets[0].source[0].index, Some(4));
        assert_eq!(
            manifest
                .unsupported_methods()
                .into_iter()
                .collect::<Vec<_>>(),
            ["binarc", "listpatch"]
        );
        assert!(manifest.copies().is_err());
    }

    #[test]
    fn expands_multi_and_normalizes_windows_paths_without_dropping_destinations() {
        let manifest = parse(b"title: Synthetic\nassets:\n- name: msg\\us\\a.bin\n  method: copy\n  multi:\n  - name: msg/fr/a.bin\n  - name: msg/us/a.bin\n  source:\n  - name: files\\data.bin\n").unwrap();
        let copies = manifest.copies().unwrap();
        assert_eq!(copies.len(), 2);
        assert_eq!(copies[0].target, "msg/us/a.bin");
        assert_eq!(copies[1].target, "msg/fr/a.bin");
        assert_eq!(copies[1].source, "files/data.bin");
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
    fn never_treats_nested_copy_as_a_file_or_ignores_package_routing() {
        for options in [
            "  package: kh2_fifth\n",
            "  platform: ps2\n",
            "  unknownBehavior: true\n",
        ] {
            let yaml = format!(
                "title: Synthetic\nassets:\n- name: data.bin\n  method: copy\n{options}  source:\n  - name: source.bin\n"
            );
            assert!(parse(yaml.as_bytes()).unwrap().copies().is_err());
        }
        let manifest = parse(b"title: Synthetic\nassets:\n- name: data.bin\n  method: copy\n  source:\n  - name: sub\n    method: copy\n    source:\n    - name: input.bin\n").unwrap();
        assert!(manifest.copies().is_err());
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
}
