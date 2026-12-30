use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write as _;
use std::path::Path;
use tempfile::TempDir;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::{InstalledTool, System, ToolError, ToolFolder, Unpacked, unpack};

const REPOSITORY: &str = "Aqua/Model-Editor";

fn zip(path: &Path, files: &[(&str, &str)]) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    for (name, text) in files {
        let options = SimpleFileOptions::default();
        if name.ends_with('/') {
            zip.add_directory(*name, options).unwrap();
        } else {
            zip.start_file(*name, options).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
    }
    zip.finish().unwrap();
}

fn unzip(files: &[(&str, &str)], open: Option<&str>) -> Result<(TempDir, Unpacked), ToolError> {
    let temp = tempfile::tempdir().unwrap();
    let download = temp.path().join("download");
    zip(&download, files);
    let folder = temp.path().join("files");
    let unpacked = unpack(
        &download,
        "Tool.ZIP",
        open,
        System::Windows,
        &folder,
        &|_, _| (),
    )?;
    for path in unpacked.files.keys() {
        assert!(folder.join(path).is_file(), "{path}");
    }
    Ok((temp, unpacked))
}

fn names(unpacked: &Unpacked) -> Vec<&str> {
    unpacked.files.keys().map(String::as_str).collect()
}

#[test]
fn the_folder_that_has_everything_is_left_out() {
    let files = [
        ("Editor-1.2/", ""),
        ("Editor-1.2/Editor.exe", "program"),
        ("Editor-1.2/data/names.json", "{}"),
    ];
    let (_temp, unpacked) = unzip(&files, None).unwrap();
    assert_eq!(names(&unpacked), ["Editor.exe", "data/names.json"]);
    assert_eq!(unpacked.program.as_deref(), Some("Editor.exe"));

    // The author can write the program with that folder or without it.
    for open in [
        "editor.exe",
        "Editor-1.2/Editor.exe",
        ".\\Editor-1.2\\Editor.exe",
    ] {
        let (_temp, unpacked) = unzip(&files, Some(open)).unwrap();
        assert_eq!(unpacked.program.as_deref(), Some("Editor.exe"), "{open}");
    }
    let error = unzip(&files, Some("Other.exe")).unwrap_err();
    assert!(matches!(error, ToolError::MissingProgram(_)));
}

/// Some programs of Windows write the folders of a ZIP like this.
#[test]
fn a_zip_can_have_windows_folders() {
    let files = [("My Tool\\Tool.exe", "tool"), ("My Tool\\data\\a.txt", "")];
    let (temp, unpacked) = unzip(&files, Some("Tool.exe")).unwrap();
    assert_eq!(unpacked.program.as_deref(), Some("Tool.exe"));
    let folder = temp.path().join("files");
    assert_eq!(fs::read_to_string(folder.join("Tool.exe")).unwrap(), "tool");
    assert!(folder.join("data/a.txt").is_file());
}

#[test]
fn without_a_clear_program_the_folder_is_opened() {
    let several = [("a.exe", ""), ("b.exe", ""), ("readme.txt", "")];
    assert_eq!(unzip(&several, None).unwrap().1.program, None);
    let deep = [("bin/a.exe", ""), ("readme.txt", "")];
    assert_eq!(unzip(&deep, None).unwrap().1.program, None);
}

#[test]
fn a_zip_cannot_write_outside_its_folder() {
    for name in [
        "../outside.exe",
        "/outside.exe",
        "C:/outside.exe",
        "a/../../outside.exe",
        "tool.exe:stream",
        "nul",
        "..\\outside.exe",
    ] {
        let error = unzip(&[("good.exe", ""), (name, "")], None).unwrap_err();
        assert!(matches!(error, ToolError::UnsafeName(_)), "{name}: {error}");
    }
    let same = unzip(&[("Tool.exe", "1"), ("tool.EXE", "2")], None).unwrap_err();
    assert!(matches!(same, ToolError::UnsafeName(_)));
}

#[test]
fn a_zip_with_links_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let download = temp.path().join("download");
    let mut writer = ZipWriter::new(File::create(&download).unwrap());
    let options = SimpleFileOptions::default();
    writer.add_symlink("link", "/etc", options).unwrap();
    writer.finish().unwrap();
    let folder = temp.path().join("files");
    let result = unpack(&download, "a.zip", None, System::Linux, &folder, &|_, _| ());
    assert!(matches!(result, Err(ToolError::UnsafeName(_))));
}

#[test]
fn a_program_without_a_zip_is_used_as_it_is() {
    let temp = tempfile::tempdir().unwrap();
    let download = temp.path().join("download");
    fs::write(&download, "program").unwrap();
    let folder = temp.path().join("files");
    let name = "Tool-1.0.AppImage";
    let unpacked = unpack(&download, name, None, System::Linux, &folder, &|_, _| ()).unwrap();
    assert_eq!(unpacked.program.as_deref(), Some(name));
    assert_eq!(fs::read_to_string(folder.join(name)).unwrap(), "program");
}

struct Tools {
    temp: TempDir,
    folder: ToolFolder,
}

impl Tools {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let folder = ToolFolder::new(temp.path().join("tools"));
        Self { temp, folder }
    }

    fn install(&self, version: &str, files: &[(&str, &str)]) -> Result<(), ToolError> {
        let download = self.temp.path().join("download.zip");
        zip(&download, files);
        let prepared = self.folder.prepare()?;
        let target = ToolFolder::files_in(prepared.path());
        let unpacked = unpack(
            &download,
            "a.zip",
            None,
            System::Windows,
            &target,
            &|_, _| (),
        )?;
        let tool = InstalledTool {
            repository: REPOSITORY.into(),
            version: version.into(),
            title: "Model Editor".into(),
            description: None,
            games: vec!["kh-birth-by-sleep-final-mix".into()],
            program: unpacked.program,
            files: unpacked.files,
        };
        fs::write(ToolFolder::picture_in(prepared.path()), "picture")?;
        self.folder.install(prepared, &tool)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.folder.files(REPOSITORY).unwrap().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn contents(&self) -> BTreeMap<String, String> {
        let mut found = BTreeMap::new();
        read_all(&self.folder.files(REPOSITORY).unwrap(), "", &mut found);
        found
    }

    /// Nothing else is left beside the tool.
    fn folders(&self) -> Vec<String> {
        let entries = fs::read_dir(self.temp.path().join("tools")).unwrap();
        let mut names: Vec<_> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

fn read_all(folder: &Path, prefix: &str, found: &mut BTreeMap<String, String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let name = format!("{prefix}{}", entry.file_name().into_string().unwrap());
        if entry.path().is_dir() {
            read_all(&entry.path(), &format!("{name}/"), found);
        } else {
            found.insert(name, fs::read_to_string(entry.path()).unwrap());
        }
    }
}

fn contents(files: &[(&str, &str)]) -> BTreeMap<String, String> {
    let files = files.iter();
    files
        .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
        .collect()
}

#[test]
fn a_tool_is_installed_found_and_deleted() {
    let tools = Tools::new();
    assert!(tools.folder.installed().unwrap().is_empty());
    assert!(matches!(
        tools.folder.find(REPOSITORY),
        Err(ToolError::NotInstalled)
    ));
    tools.install("v1", &[("Editor.exe", "one")]).unwrap();
    let installed = tools.folder.installed().unwrap();
    assert_eq!(installed.len(), 1);
    assert_eq!(
        installed[0],
        tools.folder.find("AQUA/model-editor").unwrap()
    );
    assert_eq!(installed[0].program.as_deref(), Some("Editor.exe"));
    assert_eq!(tools.folder.picture(REPOSITORY).unwrap(), b"picture");
    assert_eq!(tools.folders(), ["github.aqua.model-editor"]);

    tools.write("own.txt", "mine");
    tools.folder.remove(REPOSITORY).unwrap();
    assert!(tools.folders().is_empty());
    assert!(tools.folder.remove(REPOSITORY).is_err());
}

#[test]
fn an_update_keeps_what_the_player_and_the_tool_made() {
    let tools = Tools::new();
    let old = [
        ("Editor.exe", "one"),
        ("removed.dll", "one"),
        ("settings.ini", "default"),
        ("untouched.ini", "default"),
        ("data/table.bin", "one"),
    ];
    tools.install("v1", &old).unwrap();
    tools.write("settings.ini", "changed");
    tools.write("data/table.bin", "changed");
    tools.write("data/own.bin", "mine");
    tools.write("projects/deep/mine.txt", "mine");
    let new = [
        ("Editor.exe", "two"),
        ("settings.ini", "new default"),
        ("untouched.ini", "new default"),
        ("data/table.bin", "two"),
    ];
    tools.install("v2", &new).unwrap();
    assert_eq!(tools.folder.find(REPOSITORY).unwrap().version, "v2");
    let expected = [
        ("Editor.exe", "two"),
        ("settings.ini", "changed"),
        ("untouched.ini", "new default"),
        ("data/table.bin", "two"),
        ("data/own.bin", "mine"),
        ("projects/deep/mine.txt", "mine"),
    ];
    assert_eq!(tools.contents(), contents(&expected));
    assert_eq!(tools.folders(), ["github.aqua.model-editor"]);
}

#[test]
fn an_interrupted_update_is_finished_or_undone() {
    let tools = Tools::new();
    let root = tools.temp.path().join("tools");
    let (place, old) = (
        root.join("github.aqua.model-editor"),
        root.join(".old-github.aqua.model-editor"),
    );
    tools.install("v1", &[("Editor.exe", "one")]).unwrap();
    tools.write("own.txt", "mine");

    // The new version did not arrive to its place.
    fs::rename(&place, &old).unwrap();
    fs::create_dir(root.join(".removed-github.other.tool")).unwrap();
    fs::create_dir(root.join(".new-abcdef")).unwrap();
    tools.folder.recover().unwrap();
    assert_eq!(tools.folder.find(REPOSITORY).unwrap().version, "v1");
    // Another window can be using the folder of a new tool.
    assert_eq!(tools.folders(), [".new-abcdef", "github.aqua.model-editor"]);
    fs::remove_dir(root.join(".new-abcdef")).unwrap();

    // It arrived, but the files of the player did not.
    fs::rename(&place, &old).unwrap();
    tools.install("v2", &[("Editor.exe", "two")]).unwrap();
    assert_eq!(
        tools.contents(),
        contents(&[("Editor.exe", "two"), ("own.txt", "mine")])
    );
    assert_eq!(tools.folders(), ["github.aqua.model-editor"]);

    // Both versions are there.
    let next = Tools::new();
    next.install("v3", &[("Editor.exe", "three")]).unwrap();
    fs::rename(&place, &old).unwrap();
    let new = next.temp.path().join("tools/github.aqua.model-editor");
    fs::rename(new, &place).unwrap();
    tools.folder.recover().unwrap();
    assert_eq!(
        tools.contents(),
        contents(&[("Editor.exe", "three"), ("own.txt", "mine")])
    );
    assert_eq!(tools.folders(), ["github.aqua.model-editor"]);
}

/// Windows does not let anything change the folder of an open program.
#[cfg(windows)]
#[test]
fn an_open_tool_is_not_changed() {
    let tools = Tools::new();
    tools.install("v1", &[("Editor.exe", "one")]).unwrap();
    let program = tools.folder.files(REPOSITORY).unwrap().join("Editor.exe");
    let open = File::open(program).unwrap();
    let update = tools.install("v2", &[("Editor.exe", "two")]);
    assert!(matches!(update, Err(ToolError::InUse(title)) if title == "Model Editor"));
    assert!(matches!(
        tools.folder.remove(REPOSITORY),
        Err(ToolError::InUse(_))
    ));
    drop(open);
    assert_eq!(tools.contents(), contents(&[("Editor.exe", "one")]));
    assert_eq!(tools.folders(), ["github.aqua.model-editor"]);
}

impl Tools {
    fn with_own_files() -> Self {
        let tools = Self::new();
        tools.install("v1", &[("Editor.exe", "one")]).unwrap();
        tools.write("projects/mine.txt", "mine");
        fs::create_dir(tools.folder.files(REPOSITORY).unwrap().join("empty")).unwrap();
        tools
    }

    fn other_folder(&self) -> ToolFolder {
        ToolFolder::new(self.temp.path().join("other/tools"))
    }
}

#[test]
fn the_tools_go_to_another_folder_with_everything() {
    let tools = Tools::with_own_files();
    let other = tools.other_folder();
    let mut steps = Vec::new();
    let copies = tools
        .folder
        .copy_to(&other, &mut |done, total| {
            steps.push((done, total));
            true
        })
        .unwrap();
    // The old ones work until the end.
    assert_eq!(tools.folder.installed().unwrap().len(), 1);
    assert!(other.installed().unwrap().is_empty());
    let size = tools.folder.size();
    assert_eq!(steps.last(), Some(&(size, size)));
    copies.finish(|| Ok(())).unwrap();

    assert!(!tools.folder.root().exists());
    assert_eq!(other.size(), size);
    let files = other.files(REPOSITORY).unwrap();
    assert!(files.join("empty").is_dir());
    let mut found = BTreeMap::new();
    read_all(&files, "", &mut found);
    let expected = [("Editor.exe", "one"), ("projects/mine.txt", "mine")];
    assert_eq!(found, contents(&expected));

    // Without tools, there is only a folder to remember.
    let empty = tools
        .folder
        .copy_to(&tools.other_folder(), &mut |_, _| true);
    empty.unwrap().finish(|| Ok(())).unwrap();
    assert_eq!(other.installed().unwrap().len(), 1);
}

#[test]
fn a_move_that_does_not_finish_changes_nothing() {
    let tools = Tools::with_own_files();
    let other = tools.other_folder();
    let before = tools.contents();
    let is_as_before = || {
        assert_eq!(tools.contents(), before);
        assert_eq!(tools.folders(), ["github.aqua.model-editor"]);
        assert!(!other.root().exists());
    };
    let stopped = tools.folder.copy_to(&other, &mut |_, _| false);
    assert!(matches!(stopped, Err(ToolError::Cancelled)));
    is_as_before();

    drop(tools.folder.copy_to(&other, &mut |_, _| true).unwrap());
    is_as_before();

    let copies = tools.folder.copy_to(&other, &mut |_, _| true).unwrap();
    let error = copies.finish(|| Err(std::io::Error::other("disk"))).err();
    assert!(matches!(error, Some(ToolError::Io(_))));
    is_as_before();

    // The same folder, with another name.
    let same = ToolFolder::new(tools.temp.path().join("other/../tools"));
    fs::create_dir_all(tools.temp.path().join("other")).unwrap();
    let copies = tools.folder.copy_to(&same, &mut |_, _| false).unwrap();
    copies.finish(|| Ok(())).unwrap();
    is_as_before();
}

#[test]
fn a_tool_that_is_already_in_the_new_folder_is_not_replaced() {
    let tools = Tools::with_own_files();
    let there = Tools::with_own_files();
    there.write("projects/mine.txt", "other");
    let result = tools.folder.copy_to(&there.folder, &mut |_, _| true);
    assert!(matches!(result, Err(ToolError::AlreadyThere(title)) if title == "Model Editor"));
    assert_eq!(there.contents()["projects/mine.txt"], "other");
    assert_eq!(tools.contents()["projects/mine.txt"], "mine");
}

#[cfg(windows)]
#[test]
fn an_open_tool_is_not_moved() {
    let tools = Tools::with_own_files();
    let other = tools.other_folder();
    let program = tools.folder.files(REPOSITORY).unwrap().join("Editor.exe");
    let open = File::open(&program).unwrap();
    let result = tools.folder.copy_to(&other, &mut |_, _| true);
    assert!(matches!(result, Err(ToolError::InUse(_))));
    drop(open);

    // It was opened during the copy.
    let copies = tools.folder.copy_to(&other, &mut |_, _| true).unwrap();
    let open = File::open(&program).unwrap();
    assert!(matches!(copies.finish(|| Ok(())), Err(ToolError::InUse(_))));
    drop(open);
    assert_eq!(tools.folders(), ["github.aqua.model-editor"]);
    assert!(!other.root().exists());
}

#[test]
fn only_repositories_have_a_folder() {
    let folder = ToolFolder::new("unused".into());
    for name in [
        "",
        "tool",
        "/tool",
        "owner/",
        "a.b/tool",
        "owner/../x",
        "owner/x.",
        "o/a:b",
    ] {
        assert!(
            matches!(folder.files(name), Err(ToolError::InvalidName)),
            "{name}"
        );
    }
}
