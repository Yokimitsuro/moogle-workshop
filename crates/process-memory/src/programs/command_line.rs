//! Finds the program in the command line of a process. The games run in Wine, which shows
//! their Windows path there.

use std::path::{Component, Path};

/// The loader of Wine and Wine itself can come before the Windows program.
#[cfg(any(target_os = "linux", test))]
const WINE_ARGUMENTS: usize = 3;

/// The program as it is written, for example `Z:\games\game.exe` or `/usr/bin/steam`.
/// `None` for the tasks of the system, which have no command line.
#[cfg(any(target_os = "linux", test))]
pub(super) fn program(command_line: &[u8]) -> Option<String> {
    let mut arguments = command_line
        .split(|byte| *byte == 0)
        .take(WINE_ARGUMENTS)
        .map(String::from_utf8_lossy);
    let first = arguments.next().filter(|first| !first.is_empty())?;
    let is_windows = |argument: &str| argument.to_ascii_lowercase().ends_with(".exe");
    if is_windows(&first) {
        return Some(first.into_owned());
    }
    let windows = arguments.find(|argument| is_windows(argument));
    Some(windows.unwrap_or(first).into_owned())
}

/// The Windows program in a text with the loader of Wine and all the arguments.
#[cfg(any(target_os = "macos", test))]
pub(super) fn behind_loader(text: &str) -> Option<&str> {
    const PROGRAM: &str = ".exe";
    let lowercase = text.to_ascii_lowercase();
    let mut ends = lowercase
        .match_indices(PROGRAM)
        .map(|(start, _)| start + PROGRAM.len());
    let is_end = |end: &usize| matches!(lowercase.as_bytes().get(*end), None | Some(b' '));
    text.get(..ends.find(is_end)?)
}

pub(super) fn file_name(program: &str) -> &str {
    program.rsplit(['/', '\\']).next().unwrap_or(program)
}

/// Whether both are the same file. Wine can give several drive letters to one folder, so
/// this compares the names of the file and its folder.
pub(super) fn is_same(program: &str, path: &Path) -> bool {
    let mut written = program.rsplit(['/', '\\']);
    let names = path.components().rev().filter_map(|part| match part {
        Component::Normal(name) => name.to_str(),
        _ => None,
    });
    let mut names = names.take(2).peekable();
    names.peek().is_some()
        && names.all(|name| {
            written
                .next()
                .is_some_and(|part| part.eq_ignore_ascii_case(name))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = r"Z:\home\deck\Steam\steamapps\common\KH\KINGDOM HEARTS II FINAL MIX.exe";

    fn line(arguments: &[&str]) -> Vec<u8> {
        let mut line = arguments.join("\0").into_bytes();
        line.push(0);
        line
    }

    #[test]
    fn a_game_is_found_behind_the_loader_of_wine() {
        for arguments in [
            vec![GAME],
            vec![GAME, "-windowed"],
            vec!["/proton/bin/wine64", GAME],
            vec!["/proton/bin/wine64-preloader", "/proton/bin/wine64", GAME],
        ] {
            let program = program(&line(&arguments)).unwrap();
            assert_eq!(file_name(&program), "KINGDOM HEARTS II FINAL MIX.exe");
        }
    }

    #[test]
    fn what_only_starts_a_game_is_not_the_game() {
        let proton = ["python3", "/proton/proton", "waitforexitandrun", GAME];
        assert_eq!(program(&line(&proton)).unwrap(), "python3");
        let bridge = [r"C:\windows\system32\steam.exe", GAME];
        assert_eq!(file_name(&program(&line(&bridge)).unwrap()), "steam.exe");
        let steam = line(&["/home/deck/.local/share/Steam/ubuntu12_32/steam", "-silent"]);
        assert_eq!(file_name(&program(&steam).unwrap()), "steam");
        assert_eq!(program(b""), None);
    }

    #[test]
    fn a_game_is_found_in_a_text_with_its_arguments() {
        let line = format!("/Wine/bin/wine64-preloader /Wine/bin/wine64 {GAME} -windowed a.exe");
        let program = behind_loader(&line).unwrap();
        assert_eq!(file_name(program), "KINGDOM HEARTS II FINAL MIX.exe");
        let other = Path::new("/steamapps/common/KH/Kingdom Hearts II Final Mix.exe");
        assert!(is_same(program, other));
        assert_eq!(behind_loader("/Wine/bin/wineserver"), None);
        assert_eq!(behind_loader("/Wine/bin/wine a.exercise"), None);
    }

    #[test]
    fn the_folder_and_the_file_must_match() {
        let folder = Path::new("/run/media/card/steamapps/common/KH");
        assert!(is_same(
            GAME,
            &folder.join("Kingdom Hearts II Final Mix.exe")
        ));
        assert!(is_same(
            r"S:\common\KH\WaitTitleProject.exe",
            &folder.join("WaitTitleProject.exe")
        ));
        assert!(!is_same(GAME, &folder.join("WaitTitleProject.exe")));
        assert!(!is_same(
            r"Z:\other\WaitTitleProject.exe",
            &folder.join("WaitTitleProject.exe")
        ));
        assert!(!is_same(GAME, Path::new("/")));
    }
}
