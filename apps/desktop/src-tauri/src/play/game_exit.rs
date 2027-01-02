//! What has to be done when a game closes: give the saves of the player back, and close the
//! loading screen that stays when you exit from the menu of the game. Normally the launcher of
//! the collection closes it, but here the game starts without it.
//! A small helper does it, so it also works with the application closed.

#[cfg(unix)]
use moogle_process_memory::Program;
use moogle_process_memory::{end_program, programs, runs_from};
use moogle_saved_games::Vault;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::saves::Session;

const WORKER_ARGUMENT: &str = "--moogle-game-exit";
const LOADING_SCREEN: &str = "WaitTitleProject.exe";
/// Every game and launcher of the collections is named like this.
const GAME_NAME: &str = "KINGDOM HEARTS";
const WATCH: Duration = Duration::from_secs(15);
const INTERVAL: Duration = Duration::from_millis(200);
const PAUSE: Duration = Duration::from_secs(1);
/// Another program, such as an antivirus, can be reading a save that has just been written.
const ATTEMPTS: u32 = 30;

/// `process` is the program that was started: the game, or Wine. Playing does not depend
/// on the helper, so a failure to start it is ignored: the application gives the saves back
/// when it opens.
pub(super) fn watch(process: Option<u32>, game: &Path, saves: Option<&Session>) {
    if saves.is_none() && !game.with_file_name(LOADING_SCREEN).is_file() {
        return;
    }
    // The files inside an AppImage disappear when it is closed.
    let image = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let Some(application) = image.or_else(|| std::env::current_exe().ok()) else {
        return;
    };
    let saves = saves.map(|saves| [saves.vault.folder().into(), OsString::from(&saves.id)]);
    let _ = Command::new(application)
        .arg(WORKER_ARGUMENT)
        .arg(process.unwrap_or_default().to_string())
        .arg(game)
        .args(saves.into_iter().flatten())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Called before constructing Tauri so the helper never opens a window.
pub(crate) fn run_worker_if_requested() -> bool {
    let mut arguments = std::env::args_os().skip(1);
    if arguments
        .next()
        .is_none_or(|first| first != WORKER_ARGUMENT)
    {
        return false;
    }
    let process = arguments.next().and_then(|pid| pid.to_str()?.parse().ok());
    if let (Some(process), Some(game)) = (process, arguments.next().map(PathBuf::from)) {
        let directory = game.parent().map(Path::to_owned);
        wait_for_exit(process, &game);
        let saves = match (arguments.next(), arguments.next()) {
            (Some(folder), Some(id)) => Some(Session {
                vault: Vault::new(folder.into()),
                id: id.to_string_lossy().into_owned(),
            }),
            _ => None,
        };
        // Both are urgent: the player can open the game again at once.
        let saves = std::thread::spawn(move || saves.map(|saves| give_back(&saves, &game)));
        if let Some(directory) = directory {
            close_loading_screen(&directory, WATCH);
        }
        let _ = saves.join();
    }
    true
}

fn give_back(saves: &Session, game: &Path) {
    while is_running(game) {
        std::thread::sleep(PAUSE);
    }
    for _ in 0..ATTEMPTS {
        if saves.finish().is_ok() {
            return;
        }
        std::thread::sleep(PAUSE);
    }
}

/// Without a list of programs, it may be.
pub(super) fn is_running(game: &Path) -> bool {
    let name = game.file_name().unwrap_or_default();
    programs().map_or(true, |running| {
        running
            .iter()
            .any(|program| name.eq_ignore_ascii_case(&program.name))
    })
}

#[cfg(windows)]
fn wait_for_exit(process: u32, _: &Path) {
    moogle_process_memory::wait_for_exit(process);
}

/// Wine does not end while the loading screen is open, so this looks for the game itself.
#[cfg(unix)]
fn wait_for_exit(wine: u32, game: &Path) {
    let name = game.file_name().unwrap_or_default();
    let is_game = |one: &Program| name.eq_ignore_ascii_case(&one.name) && runs_from(one.pid, game);
    let is_running = |running: &[Program]| running.iter().any(is_game);
    let list = || programs().unwrap_or_default();
    loop {
        let running = list();
        if is_running(&running) {
            break;
        }
        if !running.iter().any(|one| one.pid == wine) {
            return;
        }
        std::thread::sleep(PAUSE);
    }
    while is_running(&list()) {
        std::thread::sleep(PAUSE);
    }
}

/// Closes the loading screen of the games in `directory` if it appears within `limit`.
/// It is left alone while a launcher or another game of that folder is running.
fn close_loading_screen(directory: &Path, limit: Duration) -> bool {
    let Ok(directory) = directory.canonicalize() else {
        return false;
    };
    let screen = directory.join(LOADING_SCREEN);
    let started = Instant::now();
    loop {
        let running = programs().unwrap_or_default();
        let screens = running
            .iter()
            .filter(|program| program.name.eq_ignore_ascii_case(LOADING_SCREEN))
            .collect::<Vec<_>>();
        if !screens.is_empty() {
            let in_use = running.iter().any(|program| {
                is_game(&program.name) && runs_from(program.pid, &directory.join(&program.name))
            });
            if !in_use {
                let closed = screens
                    .iter()
                    .filter(|program| end_program(program.pid, &screen));
                if closed.count() > 0 {
                    return true;
                }
            }
        }
        if started.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(INTERVAL);
    }
}

fn is_game(program: &str) -> bool {
    program
        .get(..GAME_NAME.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(GAME_NAME))
}

#[cfg(test)]
mod tests {
    use moogle_domain::ProfileId;
    use moogle_saved_games::{Place, Store};
    use std::process::Child;

    use super::*;

    /// A copy of a program of the system that waits until it is ended.
    struct StandIn(Child);

    impl StandIn {
        fn start(directory: &Path, name: &str) -> Self {
            let program = directory.join(name);
            std::fs::copy(waiting_program(), &program).unwrap();
            let mut command = Command::new(&program);
            #[cfg(windows)]
            std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // CREATE_NO_WINDOW
            #[cfg(unix)]
            command.arg("60");
            command.stdin(Stdio::piped());
            command.stdout(Stdio::null()).stderr(Stdio::null());
            let game = Self(command.spawn().unwrap());
            // On Linux, a new program does not have its own name until a moment later.
            let started = Instant::now();
            while !is_running(&program) && started.elapsed() < WATCH {
                std::thread::sleep(Duration::from_millis(5));
            }
            game
        }

        fn running(&mut self) -> bool {
            self.0.try_wait().unwrap().is_none()
        }

        fn stop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn waiting_program() -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/cmd.exe")
        } else {
            PathBuf::from("/bin/sleep")
        }
    }

    impl Drop for StandIn {
        fn drop(&mut self) {
            self.stop();
        }
    }

    #[test]
    fn the_saves_come_back_only_when_the_game_has_closed() {
        let temp = tempfile::tempdir().unwrap();
        let name = "KINGDOM HEARTS with saves.exe";
        let program = temp.path().join(name);
        let mut game = StandIn::start(temp.path(), name);
        assert!(is_running(&program));

        let place = Place::of(temp.path(), "kh2-final-mix", Store::Epic).unwrap();
        let vault = Vault::new(temp.path().join("vault"));
        let profile = (ProfileId::new(), "Seed");
        let id = vault.start(&place, profile, &program).unwrap();
        let saves = Session { vault, id };
        let waiting = {
            let (saves, program) = (saves.clone(), program.clone());
            std::thread::spawn(move || give_back(&saves, &program))
        };
        std::thread::sleep(INTERVAL);
        assert!(saves.vault.playing().unwrap().is_some());
        game.stop();
        waiting.join().unwrap();
        assert!(saves.vault.playing().unwrap().is_none());
    }

    #[test]
    fn the_loading_screen_left_by_a_game_is_closed() {
        let collection = tempfile::tempdir().unwrap();
        let other_collection = tempfile::tempdir().unwrap();
        let _tool = StandIn::start(collection.path(), "MelonMix.exe");
        let mut game = StandIn::start(collection.path(), "KINGDOM HEARTS II FINAL MIX.exe");
        let mut screen = StandIn::start(collection.path(), LOADING_SCREEN);
        let mut other_screen = StandIn::start(other_collection.path(), LOADING_SCREEN);

        // A launcher or game that is still running looks after its own screen.
        assert!(!close_loading_screen(collection.path(), Duration::ZERO));
        assert!(screen.running());

        game.stop();
        assert!(close_loading_screen(collection.path(), WATCH));
        assert!(!screen.running());
        assert!(other_screen.running());

        // Nothing to close, for example after leaving to Windows.
        assert!(!close_loading_screen(collection.path(), Duration::ZERO));
    }
}
