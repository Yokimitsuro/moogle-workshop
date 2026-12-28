//! Leaving a game from its own menu opens a loading screen and ends the game.
//! Steam's starter program would then open the collection launcher, which closes
//! that screen. Moogle Workshop starts the game without them, so the screen would
//! stay forever. A small helper closes it, even if the application was closed
//! while playing.
use moogle_process_memory::{end_program, program_path, programs, wait_for_exit};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const WORKER_ARGUMENT: &str = "--moogle-game-exit";
const LOADING_SCREEN: &str = "WaitTitleProject.exe";
/// Every game and launcher of the collections is named like this.
const GAME_NAME: &str = "KINGDOM HEARTS";
const WATCH: Duration = Duration::from_secs(15);
const INTERVAL: Duration = Duration::from_millis(200);

/// Playing does not depend on the helper, so a failure to start it is ignored.
pub(crate) fn watch(game: u32, directory: &Path) {
    if !directory.join(LOADING_SCREEN).is_file() {
        return;
    }
    let Ok(application) = std::env::current_exe() else {
        return;
    };
    let _ = Command::new(application)
        .arg(WORKER_ARGUMENT)
        .arg(game.to_string())
        .arg(directory)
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
    let game = arguments.next().and_then(|pid| pid.to_str()?.parse().ok());
    if let (Some(game), Some(directory)) = (game, arguments.next()) {
        wait_for_exit(game);
        close_loading_screen(Path::new(&directory), WATCH);
    }
    true
}

/// Closes the loading screen of the games in `directory` if it appears within
/// `limit`. While a launcher or another game of that folder runs, the screen is
/// theirs and is left alone.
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
                is_game(&program.name)
                    && program_path(program.pid)
                        .and_then(|path| path.canonicalize().ok())
                        .is_some_and(|path| path.parent() == Some(&directory))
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
    use super::*;
    use std::path::PathBuf;
    use std::process::Child;

    /// A command prompt waits for input until it is ended.
    struct StandIn(Child);
    impl StandIn {
        fn start(directory: &Path, name: &str) -> Self {
            use std::os::windows::process::CommandExt;
            let program = directory.join(name);
            let prompt = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
            std::fs::copy(prompt.join("System32/cmd.exe"), &program).unwrap();
            Self(
                Command::new(program)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
                    .spawn()
                    .unwrap(),
            )
        }
        fn running(&mut self) -> bool {
            self.0.try_wait().unwrap().is_none()
        }
        fn stop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    impl Drop for StandIn {
        fn drop(&mut self) {
            self.stop();
        }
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
