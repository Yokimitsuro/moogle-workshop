use moogle_domain::{Digest, EditionId, GameId, ModId, ProfileId};
use moogle_library::{ListedMod, ModLibrary, MoveDirection};
use moogle_mod_package::{MANIFEST_NAME, ModPackage, PackageLimits};
use moogle_product_catalog::{CODED_PORT, DAYS_PORT};
use moogle_profile_planner::package_record;
use sha2::{Digest as _, Sha256};
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;

use super::fixture::{pe, pe_dll};
use crate::library::storage::PreparedFolders;
use crate::play::Result;
use crate::play::apply::{Preparation, Request};
use crate::play::approved_code::ApprovedCode;
use crate::play::jobs::Job;
use crate::play::launch::prepare_for_play;
use crate::play::restore::restore_originals_for_job;
use crate::play::status::status;

const CLOUD: &str = "mods/Cloud (Moogle 00C1)";
const ORDER: &str = "saves/mods/order.ini";

struct Port {
    temp: TempDir,
    root: PathBuf,
    library: ModLibrary,
    profile: ProfileId,
    game: &'static str,
    job: Job,
    approved: ApprovedCode,
}

impl Port {
    fn new(game: &'static str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        fs::create_dir_all(temp.path().join("stage")).unwrap();
        let mut library = ModLibrary::default();
        let edition = moogle_adapter_ports::edition_for_game(game).unwrap();
        let profile = library
            .create_game_profile(
                "Port",
                EditionId::new(edition).unwrap(),
                GameId::new(game).unwrap(),
            )
            .unwrap();
        let port = Self {
            approved: ApprovedCode::new(temp.path().join("approved.json")),
            temp,
            root,
            library,
            profile,
            game,
            job: Job::new("test".into(), true),
        };
        let program = moogle_adapter_ports::program_of(game).unwrap();
        port.write(program, &pe());
        port
    }

    fn write(&self, path: &str, bytes: &[u8]) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).unwrap()
    }

    /// Adds a mod to the profile, on top of the others.
    fn add(&mut self, id: &str, files: &[(&str, &[u8])]) {
        let mut manifest = format!(
            r#"format_version = 1
id = "{id}"
name = "{id}"
version = "1.0.0"
authors = ["Moogle Workshop tests"]
[[variants]]
id = "default"
games = ["{}"]
editions = ["{}"]
"#,
            self.game,
            moogle_adapter_ports::edition_for_game(self.game).unwrap(),
        );
        let path = self.temp.path().join(format!("{id}.khmod"));
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (index, (target, bytes)) in files.iter().enumerate() {
            manifest.push_str(&format!(
                r#"[[variants.operations]]
kind = "replace"
target = {{ path = "{target}" }}
source = "content/{index}.bin"
size = {}
sha256 = "{}"
"#,
                bytes.len(),
                Digest::new(Sha256::digest(bytes).into()),
            ));
            let name = format!("content/{index}.bin");
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.start_file(MANIFEST_NAME, SimpleFileOptions::default())
            .unwrap();
        zip.write_all(manifest.as_bytes()).unwrap();
        zip.finish().unwrap();
        let record = package_record(&ModPackage::open(path, &PackageLimits::default()).unwrap());
        let key = record.key.clone();
        self.library.import_package(record).unwrap();
        self.library
            .assign_mod(self.profile, key.clone(), "default", 1)
            .unwrap();
        self.enable(id, true);
    }

    fn enable(&mut self, id: &str, enabled: bool) {
        let id = ModId::new(id).unwrap();
        self.library
            .set_mod_enabled(self.profile, &id, enabled)
            .unwrap();
    }

    fn prepare(&self, profile: Option<ProfileId>, consent: Option<&str>) -> Result<Preparation> {
        let request = Request {
            library: &self.library,
            profile,
            root: &self.root,
            language: "dt",
            stage: &self.temp.path().join("stage"),
            prepared: &PreparedFolders::default(),
            job: &self.job,
            prefer_direct_overlays: true,
            consent,
            approved: Some(&self.approved),
        };
        prepare_for_play(&request, self.game, &mut || Ok(()))
    }

    fn play(&self, profile: Option<ProfileId>) {
        let prepared = self.prepare(profile, None).unwrap();
        assert!(matches!(prepared, Preparation::Ready));
    }

    fn installed(&self) -> Vec<String> {
        let status = status(&self.root).unwrap();
        let files = status.transactions.into_iter().flat_map(|one| one.files);
        files.map(|file| file.replace('\\', "/")).collect()
    }
}

#[test]
fn a_mod_of_days_goes_to_its_own_folder() {
    let mut port = Port::new(DAYS_PORT);
    port.write("mods/Mine/files/ui/a.bin", b"mine");
    port.add(
        "mod.cloud",
        &[(&format!("{CLOUD}/files/ui/a.bin"), b"cloud")],
    );
    port.play(Some(port.profile));
    assert_eq!(port.read(&format!("{CLOUD}/files/ui/a.bin")), "cloud");
    assert_eq!(port.read(ORDER), "Cloud (Moogle 00C1) = on\n");
    assert_eq!(port.installed(), [CLOUD]);

    for without_mods in [None, Some(port.profile)] {
        port.enable("mod.cloud", without_mods.is_none());
        port.play(Some(port.profile));
        port.play(without_mods);
        assert!(!port.root.join(CLOUD).exists());
        assert_eq!(port.read(ORDER), "");
    }
    // Restoring also deletes the mods that are waiting.
    assert_eq!(port.installed().len(), 1);
    restore_originals_for_job(&port.root, &port.job).unwrap();
    assert!(port.installed().is_empty());
    assert_eq!(port.read("mods/Mine/files/ui/a.bin"), "mine");
}

#[test]
fn a_library_of_days_needs_permission_once() {
    let mut port = Port::new(DAYS_PORT);
    let library = pe_dll(1);
    port.add("mod.cloud", &[(&format!("{CLOUD}/native/a.dll"), &library)]);
    let Preparation::LuaConsent {
        key,
        mods,
        existing_runtime,
        ..
    } = port.prepare(Some(port.profile), None).unwrap()
    else {
        panic!("the library was not reviewed");
    };
    assert!(existing_runtime && !port.root.join(CLOUD).exists());
    assert_eq!(mods[0].name, "mod.cloud");
    assert_eq!(mods[0].files, ["native/a.dll"]);
    let accepted = port.prepare(Some(port.profile), Some(&key)).unwrap();
    assert!(matches!(accepted, Preparation::Ready));
    assert!(port.root.join(CLOUD).join("native/a.dll").is_file());
    port.play(None);
    port.play(Some(port.profile));
}

#[test]
fn the_files_of_coded_come_back() {
    let mut port = Port::new(CODED_PORT);
    port.write("hd/Sora.png", b"sora");
    port.write("sd/OFFLINE0.TXT", b"munny");
    port.add(
        "mod.low",
        &[("hd/Sora.png", b"low"), ("hd/new.png", b"new")],
    );
    port.play(Some(port.profile));
    assert_eq!(port.read("hd/Sora.png"), "low");
    assert_eq!(port.installed(), ["hd/new.png", "hd/Sora.png"]);
    port.play(Some(port.profile));

    // Another version of the profile starts from the original files.
    port.enable("mod.low", false);
    port.add("mod.other", &[("lang/es/text.txt", b"text")]);
    port.play(Some(port.profile));
    assert_eq!(port.read("hd/Sora.png"), "sora");
    assert_eq!(port.installed(), ["lang/es/text.txt"]);

    port.play(None);
    assert!(port.installed().is_empty());
    assert!(!port.root.join("lang").exists() && !port.root.join("hd/new.png").exists());
    assert_eq!(port.read("sd/OFFLINE0.TXT"), "munny");
}

#[test]
fn a_profile_of_coded_survives_an_update_of_the_game() {
    let mut port = Port::new(CODED_PORT);
    port.write("hd/Sora.png", b"sora");
    port.add("mod.one", &[("hd/Sora.png", b"mod")]);
    port.play(Some(port.profile));
    port.write("hd/Sora.png", b"sora 1.1");
    port.play(Some(port.profile));
    assert_eq!(port.read("hd/Sora.png"), "mod");
    port.play(None);
    assert_eq!(port.read("hd/Sora.png"), "sora 1.1");
}

#[test]
fn a_bad_mod_does_not_take_out_the_current_profile() {
    let mut port = Port::new(CODED_PORT);
    port.write("sd/OFFLINE0.TXT", b"munny");
    port.add("mod.good", &[("hd/new.png", b"new")]);
    port.play(Some(port.profile));
    port.add("mod.bad", &[("sd/OFFLINE0.TXT", b"0")]);
    assert!(port.prepare(Some(port.profile), None).is_err());
    assert_eq!(port.installed(), ["hd/new.png"]);
    assert_eq!(port.read("sd/OFFLINE0.TXT"), "munny");
}

#[test]
fn a_profile_says_which_mods_of_the_player_are_on() {
    let mut port = Port::new(DAYS_PORT);
    port.write("mods/Mine/files/ui/a.bin", b"mine");
    port.write("mods/Pack/a.bin", b"pack");
    let choose = |port: &mut Port, enabled| {
        port.library
            .set_folder_mod_enabled(port.profile, "Pack".into(), enabled)
            .unwrap();
        port.play(Some(port.profile));
    };
    choose(&mut port, false);
    assert_eq!(port.read(ORDER), "Mine = on\nPack = off\n");
    assert_eq!(port.installed(), [ORDER]);

    let file = format!("{CLOUD}/files/ui/a.bin");
    port.add("mod.cloud", &[(&file, b"cloud")]);
    port.play(Some(port.profile));
    let list = "Cloud (Moogle 00C1) = on\nMine = on\nPack = off\n";
    assert_eq!(port.read(ORDER), list);
    choose(&mut port, true);
    assert_eq!(port.read(ORDER), list.replace("off", "on"));

    choose(&mut port, false);
    port.play(None);
    assert_eq!(port.read(ORDER), "Mine = on\nPack = on\n");
    choose(&mut port, false);
    restore_originals_for_job(&port.root, &port.job).unwrap();
    assert_eq!(port.read(ORDER), "Mine = on\nPack = on\n");
    assert!(port.installed().is_empty());
}

#[test]
fn a_profile_says_the_order_of_all_the_mods() {
    let mut port = Port::new(DAYS_PORT);
    port.write("mods/Mine/files/ui/a.bin", b"mine");
    port.write("mods/Pack/a.bin", b"pack");
    port.write(ORDER, b"Mine = on\nPack = on\n");
    let file = format!("{CLOUD}/files/ui/a.bin");
    port.add("mod.cloud", &[(&file, b"cloud")]);
    let first = |port: &mut Port, moved: ListedMod| {
        let folders = ["Mine".to_owned(), "Pack".to_owned()];
        port.library
            .move_mod(port.profile, moved, MoveDirection::First, &folders)
            .unwrap();
        port.play(Some(port.profile));
        port.read(ORDER)
    };
    let pack = || ListedMod::Folder("Pack".into());
    let list = "Pack = on\nCloud (Moogle 00C1) = on\nMine = on\n";
    assert_eq!(first(&mut port, pack()), list);
    let list = "Mine = on\nPack = on\nCloud (Moogle 00C1) = on\n";
    assert_eq!(first(&mut port, ListedMod::Folder("Mine".into())), list);
    first(&mut port, pack());

    // Also when all the mods of the profile are off.
    port.enable("mod.cloud", false);
    port.play(Some(port.profile));
    assert_eq!(port.read(ORDER), "Pack = on\nMine = on\n");
    port.play(None);
    assert_eq!(port.read(ORDER), "Mine = on\nPack = on\n");
}
