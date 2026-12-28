//! Builds the changed packages in a temporary folder outside the game.

use moogle_adapter_api::ContentProvider;
use moogle_domain::{ArchiveRecipe, ContentRef, ListPatchKind, PatchPlan};
use moogle_formats_pc_package::{BaseReplacement, Replacement, rebuild_with_base};
use moogle_transaction::{StagedBuild, StagedChange};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::adapter::Kh1PcAdapter;
use crate::archive::{
    ArchiveBuildContext, apply_root_list_patches, bar_replacements, is_bar_format,
    maximum_table_size, rebuild_archive_recipe_file, write_bar,
};
use crate::content::stage_content;
use crate::error::{Error, Result};
use crate::io;
use crate::pair::{bundles_for_route, copy_decoded_route, route_decoded_size};
use crate::prepared::{PairValidation, PreparedPcHdBuild, relative};
use crate::progress::{BuildEvent, Observer};
use crate::routes::{Route, RouteAction, RouteTarget};

impl Kh1PcAdapter {
    /// Finds every target first and then writes the new files. Nothing is installed.
    /// `parent` must exist outside the game, better on the same disk.
    pub fn prepare(
        &self,
        plan: &PatchPlan,
        content: &dyn ContentProvider,
        parent: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<PreparedPcHdBuild> {
        let routes = self.routes(plan, observer)?;
        self.revalidate(observer)?;
        let parent = io::root(parent)?;
        if parent.starts_with(&self.root) || self.root.starts_with(&parent) {
            return Err(Error::Invalid("staging must be outside the installation"));
        }
        let mut routes_by_pair: BTreeMap<usize, Vec<&Route>> = BTreeMap::new();
        for route in &routes {
            routes_by_pair.entry(route.pair).or_default().push(route);
        }
        let required = self.staging_bytes(&routes, routes_by_pair.keys().copied())?;
        let available = fs2::available_space(&parent)?;
        if required > available {
            return Err(Error::Space {
                required,
                available,
            });
        }
        let temporary = tempfile::Builder::new()
            .prefix(&format!("moogle-{game}-stage-", game = self.game))
            .tempdir_in(parent)?;
        let mut staging = Staging {
            adapter: self,
            content,
            directory: temporary.path(),
            sequence: 0,
        };
        let mut changes = Vec::new();
        let mut pairs = Vec::new();
        for (position, routes) in routes_by_pair {
            let (files, validation) = staging.pair(position, &routes, observer)?;
            changes.extend(files);
            pairs.push(validation);
        }
        self.revalidate(observer)?;
        let prepared = PreparedPcHdBuild {
            game: self.game,
            build: StagedBuild {
                plan_id: plan.id(),
                staging_root: temporary.path().to_owned(),
                changes,
            },
            _temporary: temporary,
            root: self.root.clone(),
            plan: plan.clone(),
            pairs,
            executable: self.executable.clone(),
            executable_digest: self.executable_digest,
            lua_review: None,
        };
        // The files were hashed just now, so only their structure is checked here.
        // The installer checks the digests again before it changes the game.
        prepared.validate_structure(&prepared.build, observer)?;
        Ok(prepared)
    }

    /// Disk space for the new files and their temporary copies.
    fn staging_bytes(&self, routes: &[Route], pairs: impl Iterator<Item = usize>) -> Result<u64> {
        const TOO_LARGE: Error = Error::Invalid("staging size");
        let mut required = 16 * 1024 * 1024_u64;
        for route in routes {
            required = required
                .checked_add(self.route_staging_bytes(route)?)
                .ok_or(TOO_LARGE)?;
        }
        for pair in pairs {
            let index = &self.pairs[pair].index;
            required = (index.entries().len() as u64)
                .checked_mul(32)
                .and_then(|size| size.checked_add(index.package_size()))
                .and_then(|size| size.checked_add(required))
                .ok_or(TOO_LARGE)?;
        }
        Ok(required)
    }

    fn route_staging_bytes(&self, route: &Route) -> Result<u64> {
        // The new content is stored twice, next to the original one.
        let size = |new: u64, original: u64, name: &'static str| {
            new.checked_mul(2)
                .and_then(|size| size.checked_add(original))
                .and_then(|size| size.checked_add(16))
                .ok_or(Error::Invalid(name))
        };
        let original = || {
            route_decoded_size(
                &bundles_for_route(&self.root, &self.pairs[route.pair], route.bundle)?,
                &route.target,
            )
        };
        match &route.action {
            RouteAction::Replace(content) => size(content.size, 0, "staging size"),
            RouteAction::CopyOriginal(source) => size(
                self.original_decoded_size(source)?,
                0,
                "original source staging size",
            ),
            RouteAction::ListPatch { patches, .. } => {
                let patches = patches
                    .iter()
                    .try_fold(0_u64, |total, patch| total.checked_add(patch.size))
                    .ok_or(Error::Invalid("list patch staging size"))?;
                size(patches, original()?, "list patch staging size")
            }
            RouteAction::Transform(recipe) => {
                let recipe = recipe
                    .required_staging_bytes()
                    .map_err(|_| Error::Invalid("recipe staging size"))?;
                size(recipe, original()?, "recipe staging size")
            }
        }
    }
}

/// Writes the new files of one build into a temporary folder.
struct Staging<'a> {
    adapter: &'a Kh1PcAdapter,
    content: &'a dyn ContentProvider,
    directory: &'a Path,
    /// Numbers the temporary files of nested archives.
    sequence: u64,
}

impl Staging<'_> {
    /// Rebuilds one HED/PKG pair with everything that `routes` change in it.
    fn pair(
        &mut self,
        position: usize,
        routes: &[&Route],
        observer: &mut Observer<'_>,
    ) -> Result<([StagedChange; 2], PairValidation)> {
        let pair = &self.adapter.pairs[position];
        let original_pkg = io::file(&self.adapter.root, &pair.pkg)?;
        let original_digest = io::hash(&original_pkg, observer)?;
        let mut sections: BTreeMap<usize, Vec<Replacement>> = BTreeMap::new();
        let mut bases: BTreeMap<usize, BaseReplacement> = BTreeMap::new();
        for (number, route) in routes.iter().enumerate() {
            let payload = self.route(route, &format!("{position}-{number}"), observer)?;
            match &route.target {
                RouteTarget::Base => {
                    bases.insert(route.bundle, payload);
                }
                RouteTarget::Section(name) => {
                    sections.entry(route.bundle).or_default().push(Replacement {
                        name: name.clone(),
                        path: payload.path,
                        size: payload.size,
                        sha256: payload.sha256,
                    });
                }
            }
        }
        let hed_path = relative(format!("{position}.hed"));
        let pkg_path = relative(format!("{position}.pkg"));
        let mut hed = File::create_new(self.directory.join(hed_path.as_path()))?;
        let mut pkg = File::create_new(self.directory.join(pkg_path.as_path()))?;
        let index = rebuild_with_base(
            &pair.index,
            &mut File::open(&original_pkg)?,
            &sections,
            &bases,
            &mut hed,
            &mut pkg,
            &mut |completed, total| {
                observer(BuildEvent {
                    phase: "building-package",
                    completed,
                    total,
                })
            },
        )?;
        hed.sync_all()?;
        pkg.sync_all()?;
        drop(hed);
        drop(pkg);
        if io::hash(&original_pkg, observer)? != original_digest {
            return Err(Error::Changed);
        }
        let mut change = |destination: &PathBuf, staged_path, original| -> Result<StagedChange> {
            let staged: &moogle_domain::InstallPath = &staged_path;
            Ok(StagedChange {
                destination: relative(destination),
                new_digest: io::hash(&self.directory.join(staged.as_path()), observer)?,
                staged_path,
                original_digest: Some(original),
            })
        };
        let changes = [
            change(&pair.pkg, pkg_path, original_digest)?,
            change(&pair.hed, hed_path, pair.hed_digest)?,
        ];
        let validation = PairValidation {
            hed: relative(&pair.hed),
            pkg: relative(&pair.pkg),
            index,
            affected: sections.keys().chain(bases.keys()).copied().collect(),
        };
        Ok((changes, validation))
    }

    /// Writes the new content of one target. `name` is unique in this build.
    fn route(
        &mut self,
        route: &Route,
        name: &str,
        observer: &mut Observer<'_>,
    ) -> Result<BaseReplacement> {
        match &route.action {
            RouteAction::Replace(content) => {
                let path = self.directory.join(format!("payload-{name}"));
                stage_content(self.content, content, path, observer)
            }
            RouteAction::CopyOriginal(source) => {
                let bytes = self.adapter.read_original_asset(source, observer)?;
                self.write(format!("original-source-{name}"), &bytes, observer)
            }
            RouteAction::ListPatch { kind, patches } => {
                let bytes = self.list_table(route, kind, patches, observer)?;
                self.write(format!("list-output-{name}"), &bytes, observer)
            }
            RouteAction::Transform(recipe) => self.archive(route, recipe, name, observer),
        }
    }

    fn list_table(
        &self,
        route: &Route,
        kind: &ListPatchKind,
        patches: &[ContentRef],
        observer: &mut Observer<'_>,
    ) -> Result<Vec<u8>> {
        let bundle = self.bundle(route)?;
        let size = usize::try_from(route_decoded_size(&bundle, &route.target)?)
            .map_err(|_| Error::Invalid("list table size"))?;
        if size > maximum_table_size(kind) {
            return Err(Error::Invalid("list table size"));
        }
        let mut bytes = Vec::with_capacity(size);
        self.copy_original(route, &bundle, &mut bytes, "reading-list-table", observer)?;
        apply_root_list_patches(kind, patches, bytes, self.content, observer)
    }

    fn archive(
        &mut self,
        route: &Route,
        recipe: &ArchiveRecipe,
        name: &str,
        observer: &mut Observer<'_>,
    ) -> Result<BaseReplacement> {
        let bundle = self.bundle(route)?;
        let input = self.directory.join(format!("archive-input-{name}"));
        let mut file = File::create_new(&input)?;
        self.copy_original(route, &bundle, &mut file, "reading-archive", observer)?;
        file.sync_all()?;
        drop(file);
        let context = ArchiveBuildContext {
            installation: Some(self.adapter),
            content: self.content,
            temporary: self.directory,
        };
        let sequence = &mut self.sequence;
        let output = if is_bar_format(recipe.format) {
            let phase = "preparing-archive-recipe";
            let edits = bar_replacements(&context, &input, recipe, phase, sequence, observer)?;
            let output = self.directory.join(format!("archive-output-{name}"));
            write_bar(&input, &output, &edits, "building-archive", observer)?;
            output
        } else {
            rebuild_archive_recipe_file(&context, &input, recipe, sequence, observer)?
        };
        staged_file(output, observer)
    }

    fn bundle(&self, route: &Route) -> Result<moogle_formats_pc_package::Bundle> {
        let pair = &self.adapter.pairs[route.pair];
        bundles_for_route(&self.adapter.root, pair, route.bundle)
    }

    fn copy_original(
        &self,
        route: &Route,
        bundle: &moogle_formats_pc_package::Bundle,
        output: &mut impl Write,
        phase: &'static str,
        observer: &mut Observer<'_>,
    ) -> Result<()> {
        let package = io::file(&self.adapter.root, &self.adapter.pairs[route.pair].pkg)?;
        let mut package = File::open(package)?;
        copy_decoded_route(bundle, &route.target, &mut package, output, phase, observer)?;
        Ok(())
    }

    fn write(
        &self,
        name: String,
        bytes: &[u8],
        observer: &mut Observer<'_>,
    ) -> Result<BaseReplacement> {
        let path = self.directory.join(name);
        let mut file = File::create_new(&path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        staged_file(path, observer)
    }
}

/// Describes a file that is already in the temporary folder.
fn staged_file(path: PathBuf, observer: &mut Observer<'_>) -> Result<BaseReplacement> {
    let size = std::fs::metadata(&path)?.len();
    let sha256 = *io::hash(&path, observer)?.as_bytes();
    Ok(BaseReplacement { path, size, sha256 })
}
