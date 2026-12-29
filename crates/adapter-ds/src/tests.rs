//! A made-up ROM with a few small files.

use moogle_adapter_api::{AdapterError, ContentProvider, Observer};
use moogle_domain::{
    AssetTarget, ContentRef, Digest, InstallationId, ModId, PatchAction, PatchOperation, PatchPlan,
    VirtualPath,
};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use tempfile::TempDir;

use crate::copy::checksum;
use crate::{Error, ModdedGame, Rom, is_saved_game};

const NAMES: usize = 0x400;
const PLACES: usize = 0x600;
const FIRST: usize = 0x800;
const SIZE: usize = 0x20000;

fn put(rom: &mut [u8], position: usize, number: usize) {
    let bytes = u32::try_from(number).unwrap().to_le_bytes();
    rom[position..position + 4].copy_from_slice(&bytes);
}

/// It has `top.bin`, `UI/one.p2` and `UI/two.p2`, each one with 0x100 bytes.
fn rom() -> Vec<u8> {
    let mut rom = vec![0xff; SIZE];
    rom[..0x200].fill(0);
    rom[..12].copy_from_slice(b"MOOGLE TEST ");
    rom[0x0c..0x10].copy_from_slice(b"YKGP");
    // The root has the first file and the folder, and the folder has the other two.
    let mut names = vec![16, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 1, 0, 0, 0xf0];
    names.extend(b"\x07top.bin\x82UI\x01\xf0\0");
    let folder = names.len();
    names.extend(b"\x06one.p2\x06two.p2\0");
    names[8] = u8::try_from(folder).unwrap();
    rom[NAMES..NAMES + names.len()].copy_from_slice(&names);
    put(&mut rom, 0x40, NAMES);
    put(&mut rom, 0x44, names.len());
    put(&mut rom, 0x48, PLACES);
    put(&mut rom, 0x4c, 3 * 8);
    for (file, letter) in b"012".iter().enumerate() {
        let start = FIRST + file * 0x200;
        put(&mut rom, PLACES + file * 8, start);
        put(&mut rom, PLACES + file * 8 + 4, start + 0x100);
        rom[start..start + 0x100].fill(*letter);
    }
    put(&mut rom, 0x80, FIRST + 0x500);
    rom
}

#[derive(Default)]
struct Content {
    files: BTreeMap<Digest, Vec<u8>>,
    read: AtomicUsize,
}

impl ContentProvider for Content {
    fn copy_to(&self, content: &ContentRef, output: &mut dyn Write) -> Result<(), AdapterError> {
        self.read.fetch_add(1, Ordering::Relaxed);
        Ok(output.write_all(&self.files[&content.digest])?)
    }
}

/// The last file has the highest priority.
fn plan(files: &[(&str, &[u8])]) -> (PatchPlan, Content) {
    let mut content = Content::default();
    let operations = files.iter().enumerate().map(|(index, (target, bytes))| {
        let digest = Digest::new(Sha256::digest(bytes).into());
        content.files.insert(digest, bytes.to_vec());
        let package = ModId::new(format!("mod.{index}")).unwrap();
        PatchOperation {
            source_mod: package.clone(),
            target: AssetTarget::Path(VirtualPath::new(*target).unwrap()),
            action: PatchAction::Replace(ContentRef {
                package,
                path: VirtualPath::new("content/file.bin").unwrap(),
                size: bytes.len() as u64,
                digest,
            }),
        }
    });
    let operations = operations.collect::<Vec<_>>();
    let plan = PatchPlan::new(InstallationId::new(), operations).unwrap();
    (plan, content)
}

struct Player {
    _temp: TempDir,
    original: PathBuf,
    folder: PathBuf,
    game: ModdedGame,
}

impl Player {
    fn new(rom: &[u8]) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let original = temp.path().join("roms/days.nds");
        let folder = temp.path().join("profiles");
        fs::create_dir(temp.path().join("roms")).unwrap();
        fs::write(&original, rom).unwrap();
        let game = ModdedGame::new(folder.clone(), "days-1".into());
        Self {
            _temp: temp,
            original,
            folder,
            game,
        }
    }

    fn rom(&self) -> Rom {
        Rom::open(&self.original).unwrap()
    }

    /// Returns how many files of the mods had to be read.
    fn play(&self, files: &[(&str, &[u8])]) -> Result<usize, Error> {
        self.play_watched(files, &mut |_| true)
    }

    fn play_watched(
        &self,
        files: &[(&str, &[u8])],
        observer: &mut Observer<'_>,
    ) -> Result<usize, Error> {
        let (plan, content) = plan(files);
        let copy = self.game.prepare(&self.rom(), &plan, &content, observer)?;
        assert_eq!(copy, self.folder.join("days-1.nds"));
        Ok(content.read.into_inner())
    }

    fn copy(&self) -> Vec<u8> {
        fs::read(self.folder.join("days-1.nds")).unwrap()
    }

    /// The names of what is in the folder of the profiles.
    fn files(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.folder).unwrap();
        let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        let mut names = names.collect::<Vec<_>>();
        names.sort();
        names
    }
}

/// A file of a ROM, found in the same way as a game does.
fn file<'a>(player: &Player, copy: &'a [u8], path: &str) -> &'a [u8] {
    let written = player.folder.join("read.bin");
    fs::write(&written, copy).unwrap();
    let rom = Rom::open(&written).unwrap();
    fs::remove_file(written).unwrap();
    let place = rom.places[rom.find(path).unwrap()];
    &copy[place.start as usize..place.end as usize]
}

#[test]
fn the_mods_go_into_a_copy() {
    let original = rom();
    let player = Player::new(&original);
    let (small, big) = ([b's'; 0x80], vec![b'b'; 0x300]);
    // Capital letters do not matter, as in Windows.
    let read = player.play(&[("ui/ONE.p2", &small), ("UI/two.p2", &big)]);
    assert_eq!(read.unwrap(), 2);
    assert_eq!(fs::read(&player.original).unwrap(), original);

    let copy = player.copy();
    assert_eq!(copy.len(), SIZE);
    assert_eq!(file(&player, &copy, "UI/one.p2"), small);
    assert_eq!(file(&player, &copy, "UI/two.p2"), big);
    assert_eq!(file(&player, &copy, "top.bin"), [b'0'; 0x100]);
    // The small one is where it was, and the big one after everything else.
    assert_eq!(copy[FIRST + 0x200], b's');
    assert_eq!(copy[0xe00..0x1100], big);
    assert_eq!(copy[0x80..0x84], 0x1100_u32.to_le_bytes());
    let sum = u16::from_le_bytes([copy[0x15e], copy[0x15f]]);
    assert_eq!(sum, checksum(&copy[..0x15e]));
}

#[test]
fn the_most_important_mod_wins() {
    let player = Player::new(&rom());
    let files: [(&str, &[u8]); 2] = [("top.bin", b"first"), ("top.bin", b"second")];
    assert_eq!(player.play(&files).unwrap(), 1);
    assert_eq!(file(&player, &player.copy(), "top.bin"), b"second");
}

#[test]
fn the_copy_is_only_made_again_when_something_changes() {
    let player = Player::new(&rom());
    assert_eq!(player.play(&[("top.bin", b"one")]).unwrap(), 1);
    assert_eq!(player.play(&[("top.bin", b"one")]).unwrap(), 0);
    assert_eq!(player.play(&[("top.bin", b"two")]).unwrap(), 1);
    assert_eq!(file(&player, &player.copy(), "top.bin"), b"two");

    // Another ROM of the player.
    let mut other = rom();
    other[SIZE - 1] = 1;
    other.push(2);
    fs::write(&player.original, &other).unwrap();
    assert_eq!(player.play(&[("top.bin", b"two")]).unwrap(), 1);
    assert_eq!(player.copy().len(), other.len());

    // A copy that somebody changed.
    fs::write(player.folder.join("days-1.nds"), b"broken").unwrap();
    assert_eq!(player.play(&[("top.bin", b"two")]).unwrap(), 1);
    assert_eq!(player.copy().len(), other.len());
}

#[test]
fn a_failure_never_leaves_half_a_copy() {
    let player = Player::new(&rom());
    player.play(&[("top.bin", b"one")]).unwrap();
    fs::write(player.folder.join("days-1.sav"), b"save").unwrap();
    for phase in ["copying-game", "installing-mods"] {
        let stopped =
            player.play_watched(&[("top.bin", b"two")], &mut |event| event.phase != phase);
        assert!(matches!(stopped, Err(Error::Cancelled)), "{phase}");
        assert_eq!(player.files(), ["days-1.sav"]);
    }
    // The application was closed in the middle.
    fs::write(player.folder.join("days-1.part"), b"half").unwrap();
    player.play(&[("top.bin", b"two")]).unwrap();
    assert_eq!(player.files(), ["days-1.mods", "days-1.nds", "days-1.sav"]);
    player.game.remove_copy().unwrap();
    assert_eq!(player.files(), ["days-1.sav"]);
}

#[test]
fn a_file_that_the_rom_does_not_have_changes_nothing() {
    let player = Player::new(&rom());
    let missing = player.play(&[("UI/three.p2", b"new")]);
    assert!(matches!(missing, Err(Error::MissingFile(path)) if path == "UI/three.p2"));
    assert!(!player.folder.exists());
}

#[test]
fn a_file_shared_by_two_names_is_not_overwritten() {
    let mut shared = rom();
    let first = shared[PLACES..PLACES + 8].to_vec();
    shared[PLACES + 8..PLACES + 16].copy_from_slice(&first);
    let player = Player::new(&shared);
    player.play(&[("top.bin", b"new")]).unwrap();
    let copy = player.copy();
    assert_eq!(file(&player, &copy, "top.bin"), b"new");
    assert_eq!(file(&player, &copy, "UI/one.p2"), [b'0'; 0x100]);
}

#[test]
fn the_game_can_grow_up_to_the_biggest_cartridge() {
    let player = Player::new(&rom());
    let big = vec![7; SIZE];
    player.play(&[("top.bin", &big)]).unwrap();
    let copy = player.copy();
    assert_eq!(copy.len(), 0xe00 + SIZE);
    assert_eq!(copy[0x14], 1);
    assert_eq!(file(&player, &copy, "top.bin"), big);

    let mut full = rom();
    put(&mut full, 0x80, 512 * 1024 * 1024 - 0x100);
    let player = Player::new(&full);
    let result = player.play(&[("top.bin", &big)]);
    assert!(matches!(result, Err(Error::Full)));
}

#[test]
fn a_damaged_rom_is_an_error() {
    let damaged = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut rom = rom();
        change(&mut rom);
        let player = Player::new(&rom);
        let result = Rom::open(&player.original);
        assert!(matches!(result, Err(Error::Damaged(_))), "{result:?}");
    };
    damaged(&|rom| rom.truncate(0x100));
    damaged(&|rom| put(rom, 0x40, SIZE));
    damaged(&|rom| put(rom, 0x44, usize::MAX >> 33));
    damaged(&|rom| put(rom, 0x44, 20));
    // A file that ends outside, or before it starts.
    damaged(&|rom| put(rom, PLACES + 4, SIZE + 1));
    damaged(&|rom| put(rom, PLACES + 4, 1));
    // More names than files, no folders, and a folder inside itself.
    damaged(&|rom| put(rom, 0x4c, 8));
    damaged(&|rom| rom[NAMES + 6] = 0);
    damaged(&|rom| rom[NAMES + 27] = 0);
    assert_eq!(Player::new(&rom()).rom().fingerprint(), "nds:YKGP");
}

#[test]
fn a_profile_starts_from_the_saved_game_of_the_player() {
    let player = Player::new(&rom());
    let own = player.folder.join("days-1.sav");
    // There is nothing to go on from.
    player.game.start_saved_game(&player.rom(), None).unwrap();
    assert!(!own.exists());

    let original = player.original.with_extension("sav");
    fs::write(&original, b"player").unwrap();
    player.game.start_saved_game(&player.rom(), None).unwrap();
    assert_eq!(fs::read(&own).unwrap(), b"player");
    // Later each one has its own.
    fs::write(&own, b"profile").unwrap();
    player.game.start_saved_game(&player.rom(), None).unwrap();
    assert_eq!(fs::read(&own).unwrap(), b"profile");
    assert_eq!(fs::read(&original).unwrap(), b"player");
}

#[test]
fn the_emulator_can_have_a_folder_for_the_saved_games() {
    let player = Player::new(&rom());
    let saves = player.folder.with_file_name("saves");
    fs::create_dir(&saves).unwrap();
    fs::write(saves.join("days.sav"), b"player").unwrap();
    let start = |saves: &Path| player.game.start_saved_game(&player.rom(), Some(saves));
    start(&saves).unwrap();
    assert_eq!(fs::read(saves.join("days-1.sav")).unwrap(), b"player");
    assert_eq!(fs::read(saves.join("days.sav")).unwrap(), b"player");
    assert!(!player.folder.exists());
}

#[test]
fn only_the_files_of_the_player_must_be_kept() {
    let is_kept = |name| is_saved_game(Path::new(name));
    assert!(is_kept("days-1.sav") && is_kept("days-1.ml1") && is_kept("notes"));
    assert!(!is_kept("days-1.nds") && !is_kept("days-1.mods") && !is_kept("days-1.part"));
}
