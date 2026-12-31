//! The `tool.yml` that an author puts in the repository.

use serde::Deserialize;

use crate::error::ToolError;

pub const MAX_RECIPE_BYTES: u64 = 64 * 1024;
const MAX_TITLE: usize = 120;
const MAX_DESCRIPTION: usize = 2_000;
const MAX_NAME: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Windows,
    Linux,
}

impl System {
    /// Tools can only be installed on these two.
    pub fn current() -> Option<Self> {
        if cfg!(windows) {
            Some(Self::Windows)
        } else if cfg!(target_os = "linux") {
            Some(Self::Linux)
        } else {
            None
        }
    }

    /// The kinds of file that can be downloaded. A program is used as it is.
    fn downloads(self) -> [&'static str; 2] {
        [".zip", self.program()]
    }

    /// How the name of a program that can be found without help ends.
    pub(crate) fn program(self) -> &'static str {
        match self {
            Self::Windows => ".exe",
            Self::Linux => ".appimage",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    pub title: Option<String>,
    pub description: Option<String>,
    windows: Option<Build>,
    linux: Option<Build>,
}

/// What to download and open in one system.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Build {
    /// A file of the last version. `*` is the part of the name that changes.
    pub download: String,
    /// The program inside a ZIP.
    pub open: Option<String>,
}

/// Unknown fields are for later versions of the application.
#[derive(Deserialize)]
struct RawRecipe {
    title: Option<String>,
    description: Option<String>,
    windows: Option<Build>,
    linux: Option<Build>,
}

impl Recipe {
    pub fn read(bytes: &[u8]) -> Result<Self, ToolError> {
        let raw: RawRecipe = serde_yaml_ng::from_slice(bytes)
            .map_err(|error| ToolError::Recipe(error.to_string()))?;
        for (build, system) in [(&raw.windows, System::Windows), (&raw.linux, System::Linux)] {
            build.as_ref().map_or(Ok(()), |build| build.check(system))?;
        }
        Ok(Self {
            title: text(raw.title, MAX_TITLE),
            description: text(raw.description, MAX_DESCRIPTION),
            windows: raw.windows,
            linux: raw.linux,
        })
    }

    pub fn build(&self, system: System) -> Option<&Build> {
        match system {
            System::Windows => self.windows.as_ref(),
            System::Linux => self.linux.as_ref(),
        }
    }
}

fn text(text: Option<String>, longest: usize) -> Option<String> {
    let text: String = text?.trim().chars().take(longest).collect();
    (!text.is_empty()).then_some(text)
}

fn ends_with(name: &str, end: &str) -> bool {
    name.to_lowercase().ends_with(end)
}

impl Build {
    fn check(&self, system: System) -> Result<(), ToolError> {
        let is_file = |name: &str| {
            name.len() <= MAX_NAME
                && !name.contains(['/', '\\'])
                && system.downloads().iter().any(|end| ends_with(name, end))
        };
        if !is_file(&self.download) {
            return Err(ToolError::Recipe(format!(
                "the download '{}' must be the name of a {} file",
                self.download,
                system.downloads().join(" or ")
            )));
        }
        let is_program = |name: &str| {
            let is_known = system != System::Windows || ends_with(name, system.program());
            is_known && relative(name).is_some()
        };
        match &self.open {
            Some(open) if !is_program(open) => Err(ToolError::Recipe(format!(
                "'{open}' is not a program inside the download"
            ))),
            _ => Ok(()),
        }
    }
}

/// A path inside a folder, written with `/`.
pub(crate) fn relative(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    let path = path.strip_prefix("./").unwrap_or(&path);
    let is_safe = path.split('/').all(moogle_domain::is_portable_name);
    is_safe.then(|| path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Recipe, ToolError> {
        Recipe::read(text.as_bytes())
    }

    #[test]
    fn a_recipe_says_what_to_download_in_each_system() {
        let recipe = read(
            "title: ' Model Editor '\ndescription: Opens models\nnew-field: 1\nwindows:\n  \
             download: Editor-*.zip\n  open: bin\\Editor.exe\nlinux:\n  download: Editor-*.AppImage\n",
        )
        .unwrap();
        assert_eq!(recipe.title.as_deref(), Some("Model Editor"));
        assert_eq!(recipe.description.as_deref(), Some("Opens models"));
        let windows = recipe.build(System::Windows).unwrap();
        assert_eq!(windows.download, "Editor-*.zip");
        assert_eq!(windows.open.as_deref(), Some("bin\\Editor.exe"));
        assert_eq!(recipe.build(System::Linux).unwrap().open, None);
        assert_eq!(read("title: ''").unwrap().title, None);
    }

    #[test]
    fn only_known_files_can_be_downloaded_and_opened() {
        let windows = |build: &str| read(&format!("windows: {{ {build} }}"));
        for good in [
            "download: Tool.zip",
            "download: '*.EXE'",
            "download: Tool.zip, open: ./Tool.exe",
        ] {
            assert!(windows(good).is_ok(), "{good}");
        }
        for bad in [
            "open: Tool.exe",
            "download: Tool.7z",
            "download: Tool.AppImage",
            "download: https://example.com/Tool.zip",
            "download: Tool.zip, open: ../Tool.exe",
            "download: Tool.zip, open: C:/Tool.exe",
            "download: Tool.zip, open: /Tool.exe",
            "download: Tool.zip, open: Tool.bat",
        ] {
            let error = windows(bad).unwrap_err().to_string();
            assert!(error.starts_with("invalid tool.yml: "), "{bad}: {error}");
        }
        assert!(read("linux: { download: Tool.zip, open: bin/tool }").is_ok());
        assert!(read("linux: { download: Tool.exe }").is_err());
    }

    #[test]
    fn the_examples_of_the_guide_can_be_used() {
        let guide = include_str!("../../../docs/making-tools.md");
        let blocks = guide.split("```yaml").skip(1);
        let examples = blocks.map(|block| block.split("```").next().unwrap());
        assert_eq!(examples.clone().count(), 4);
        for example in examples {
            // The first one is inside a list.
            let lines = example
                .lines()
                .map(|line| line.strip_prefix("   ").unwrap_or(line));
            let recipe = read(&lines.collect::<Vec<_>>().join("\n")).unwrap();
            assert!(recipe.title.is_some(), "{example}");
            assert!(recipe.build(System::Windows).is_some(), "{example}");
        }
    }
}
