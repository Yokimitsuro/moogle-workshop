//! How a game of Windows is started on Linux and Mac.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// A program with everything that it needs to start a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameCommand {
    pub program: PathBuf,
    pub arguments: Vec<OsString>,
    pub variables: Vec<(&'static str, OsString)>,
    /// Where the program is, when it belongs to an application of Flatpak.
    pub flatpak: Option<Flatpak>,
}

/// An application of Flatpak only sees its own files and the folders that it is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flatpak {
    pub application: &'static str,
    pub folders: Vec<PathBuf>,
    /// The process of the application that is open, when the game has to talk with it.
    pub joins: Option<u32>,
}

impl Flatpak {
    /// Asks Flatpak for its open applications, for `open_in`.
    pub const LIST: [&str; 2] = ["ps", "--columns=child-pid,application"];

    /// The first process of this application in the answer to `LIST`.
    #[must_use]
    pub fn open_in(&self, list: &str) -> Option<u32> {
        let processes = list.lines().filter_map(|line| {
            let (process, application) = line.trim().split_once(char::is_whitespace)?;
            (application.trim() == self.application).then_some(process)
        });
        processes.filter_map(|process| process.parse().ok()).min()
    }
}

impl GameCommand {
    /// The command that the system can run. The game starts in `directory`.
    #[must_use]
    pub fn for_system(self, directory: &Path) -> Self {
        let Some(flatpak) = self.flatpak else {
            return self;
        };
        let option = |name: &str, value: &Path| {
            let mut option = OsString::from(name);
            option.push(value);
            option
        };
        let mut arguments = vec![
            "run".into(),
            option("--command=", &self.program),
            option("--cwd=", directory),
        ];
        if let Some(process) = flatpak.joins {
            arguments.push(format!("--parent-pid={process}").into());
            arguments.push("--parent-share-pids".into());
        }
        let folders = flatpak.folders.iter();
        arguments.extend(folders.map(|folder| option("--filesystem=", folder)));
        arguments.extend(self.variables.into_iter().map(|(name, value)| {
            let mut option = OsString::from(format!("--env={name}="));
            option.push(value);
            option
        }));
        arguments.push(flatpak.application.into());
        arguments.extend(self.arguments);
        Self {
            program: "flatpak".into(),
            arguments,
            variables: Vec::new(),
            flatpak: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flatpak_application_receives_everything_in_its_options() {
        let command = GameCommand {
            program: "/tools/proton".into(),
            arguments: vec!["run".into(), "/games/KH/KH2.exe".into()],
            variables: vec![("WINEPREFIX", "/prefixes/KH".into())],
            flatpak: None,
        };
        let directory = Path::new("/games/KH");
        assert_eq!(command.clone().for_system(directory), command);

        let inside = GameCommand {
            flatpak: Some(Flatpak {
                application: "com.example.App",
                folders: vec!["/cache".into()],
                joins: Some(42),
            }),
            ..command
        };
        let inside = inside.for_system(directory);
        assert_eq!(inside.program, Path::new("flatpak"));
        assert_eq!(
            inside.arguments,
            [
                "run",
                "--command=/tools/proton",
                "--cwd=/games/KH",
                "--parent-pid=42",
                "--parent-share-pids",
                "--filesystem=/cache",
                "--env=WINEPREFIX=/prefixes/KH",
                "com.example.App",
                "run",
                "/games/KH/KH2.exe",
            ]
        );
        assert!(inside.variables.is_empty());
    }

    #[test]
    fn the_open_application_is_found_in_the_list() {
        let steam = Flatpak {
            application: "com.valvesoftware.Steam",
            folders: Vec::new(),
            joins: None,
        };
        let list = "Child-PID\tApplication\n90\tcom.valvesoftware.Steam\n12\tcom.valvesoftware.Steam\n7\torg.other.App\n";
        assert_eq!(steam.open_in(list), Some(12));
        assert_eq!(steam.open_in("7\torg.other.App\n"), None);
        assert_eq!(steam.open_in(""), None);
    }
}
