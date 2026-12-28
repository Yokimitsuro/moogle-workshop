//! Uses the Windows command line in place of a game.
#![cfg(all(windows, target_pointer_width = "64"))]

use moogle_process_memory::{MemoryPolicy, MemoryRange, ProcessMemory};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

const HEADER: u64 = 64;

/// It is closed at the end, also when a test fails.
struct Game(Child);

impl Drop for Game {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Program {
    path: PathBuf,
    sha256: [u8; 32],
    image_size: u64,
}

impl Program {
    fn command_line() -> Self {
        let windows = std::env::var_os("SystemRoot").unwrap();
        let path = PathBuf::from(windows).join("System32").join("cmd.exe");
        let bytes = std::fs::read(&path).unwrap();
        let number = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let headers = number(0x3c) as usize;
        Self {
            sha256: Sha256::digest(&bytes).into(),
            image_size: u64::from(number(headers + 0x50)),
            path,
        }
    }

    /// It waits for a key that never arrives.
    fn start(&self) -> Game {
        let mut command = Command::new(&self.path);
        command.args(["/c", "pause"]);
        command.stdin(Stdio::piped()).stdout(Stdio::null());
        Game(command.spawn().unwrap())
    }

    fn policy(&self, image_size: u64) -> MemoryPolicy {
        let header = MemoryRange {
            rva: 0..HEADER,
            writable: false,
        };
        MemoryPolicy::new(image_size, vec![header]).unwrap()
    }

    fn attach(&self, game: &Game, sha256: [u8; 32], size: u64) -> Result<ProcessMemory, String> {
        let id = game.0.id();
        // Windows needs a moment to load the program.
        for _ in 0..100 {
            match ProcessMemory::attach(id, &self.path, sha256, self.policy(size), false) {
                Err(error) if error.starts_with("Cannot identify the game image") => {
                    sleep(Duration::from_millis(50));
                }
                result => return result,
            }
        }
        Err("The program did not load".into())
    }
}

#[test]
fn reads_only_the_allowed_memory_of_the_expected_program() {
    let program = Program::command_line();
    let mut game = program.start();
    let memory = program
        .attach(&game, program.sha256, program.image_size)
        .unwrap();
    assert_eq!(memory.read(0, 2).unwrap(), b"MZ");
    assert!(memory.read(HEADER, 1).is_err());
    assert!(memory.write(0, b"MZ").is_err());

    game.0.kill().unwrap();
    game.0.wait().unwrap();
    assert!(memory.alive().is_err());
    assert!(memory.read(0, 2).is_err());
}

#[test]
fn rejects_another_version_or_another_program() {
    let program = Program::command_line();
    let game = program.start();
    let changed = program.attach(&game, [0; 32], program.image_size);
    assert_eq!(changed.err().unwrap(), "Game executable build changed");
    let larger = program.attach(&game, program.sha256, program.image_size + 0x1000);
    assert_eq!(
        larger.err().unwrap(),
        "Loaded game image size differs from the build contract"
    );

    let mut other = Program::command_line();
    other.path = std::env::current_exe().unwrap();
    other.sha256 = Sha256::digest(std::fs::read(&other.path).unwrap()).into();
    let wrong = other.attach(&game, other.sha256, other.image_size);
    assert_eq!(
        wrong.err().unwrap(),
        "Launched process is not the selected game executable"
    );
}
