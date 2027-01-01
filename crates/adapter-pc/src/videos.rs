//! The videos of the collections. They are loose files, outside the packages of the games.

use moogle_domain::{ContentRef, InstallPath};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::adapter::PcAdapter;
use crate::error::{Error, Result};
use crate::games;

/// Each store has its own folder. Inside it, the one of each game changes with the version.
const STORES: [&str; 2] = ["STEAM", "EPIC"];
const EXTENSION: &str = "mp4";

/// A video of a mod, and its place in the installed game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Video {
    pub destination: InstallPath,
    pub content: ContentRef,
}

/// The name that the mods use for a video of a game: `KH1Movie/OPN.mp4`. `path` can have other
/// folders before. Any other file gives nothing.
#[must_use]
pub fn video_path(game: &str, path: &str) -> Option<String> {
    let folder = games::find(game)?.videos;
    let wanted = folder.split('/').collect::<Vec<_>>();
    let names = path.split('/').collect::<Vec<_>>();
    let is_folder = |names: &[&str]| {
        let mut names = names.iter().zip(&wanted);
        names.all(|(name, wanted)| name.eq_ignore_ascii_case(wanted))
    };
    let start = names.windows(wanted.len()).position(is_folder)?;
    let inside = &names[start + wanted.len()..];
    let (_, extension) = inside.last()?.rsplit_once('.')?;
    let is_video = extension.eq_ignore_ascii_case(EXTENSION);
    is_video.then(|| format!("{folder}/{}", inside.join("/")))
}

/// Whether a game has videos that the mods can change.
#[must_use]
pub fn has_videos(game: &str) -> bool {
    games::find(game).is_some()
}

/// Whether a path of the installation is a video of one of these games.
#[must_use]
pub fn is_video_install_path(path: &str) -> bool {
    let path = path.replace('\\', "/");
    let store = path.split('/').next().unwrap_or_default();
    STORES.iter().any(|name| name.eq_ignore_ascii_case(store))
        && games::GAMES
            .iter()
            .any(|game| video_path(game.id, &path).is_some())
}

impl PcAdapter {
    /// Where the installed game has a video, by the name of [`video_path`]. A new one goes next to
    /// the others, and without any other there is no place for it.
    pub(crate) fn video_places(&self, video: &str) -> Result<Vec<PathBuf>> {
        let mut places = Vec::new();
        for store in STORES {
            let folders = match fs::read_dir(self.root.join(store)) {
                Err(error) if error.kind() == ErrorKind::NotFound => continue,
                folders => folders?,
            };
            for folder in folders {
                places.push(Path::new(store).join(folder?.file_name()).join(video));
            }
        }
        places.sort();
        let folder = games::find(self.game).map_or("", |game| game.videos);
        let depth = video.matches('/').count() - folder.matches('/').count();
        places.retain(|place| {
            let videos = place.ancestors().nth(depth);
            videos.is_some_and(|videos| self.root.join(videos).is_dir())
        });
        if places.iter().any(|place| self.root.join(place).is_file()) {
            places.retain(|place| self.root.join(place).is_file());
        } else {
            places.truncate(1);
        }
        Ok(places)
    }

    pub(crate) fn place_videos(&self, videos: Vec<(String, ContentRef)>) -> Result<Vec<Video>> {
        let mut placed = Vec::new();
        for (video, content) in videos {
            let places = self.video_places(&video)?;
            if places.is_empty() {
                return Err(Error::Missing(video));
            }
            for place in places {
                placed.push(Video {
                    destination: InstallPath::new(place)
                        .map_err(|_| Error::Unsupported(video.clone()))?,
                    content: content.clone(),
                });
            }
        }
        Ok(placed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BBS_GAME, KH1_GAME, KH2_GAME};

    #[test]
    fn a_video_can_be_in_other_folders() {
        for path in [
            "KH1Movie/OPN.mp4",
            "STEAM/dt/KH1Movie/OPN.mp4",
            "a/kh1movie/OPN.mp4",
        ] {
            assert_eq!(
                video_path(KH1_GAME, path).as_deref(),
                Some("KH1Movie/OPN.mp4")
            );
        }
        assert_eq!(
            video_path(KH2_GAME, "juefigs/KH2ReSource/zmovie/en/opn.MP4").as_deref(),
            Some("KH2ReSource/zmovie/en/opn.MP4")
        );
        for (game, path) in [
            (KH1_GAME, "KH1Movie/readme.txt"),
            (KH1_GAME, "KH1Movie"),
            (KH1_GAME, "OPN.mp4"),
            (KH2_GAME, "KH1Movie/OPN.mp4"),
            (BBS_GAME, "movie/EN/OPN.mp4"),
            ("kh3-remind", "Movies/a.mp4"),
        ] {
            assert_eq!(video_path(game, path), None, "{path}");
        }
    }

    #[test]
    fn only_the_videos_of_the_game_can_be_installed() {
        for path in [
            "STEAM\\dt\\KH1Movie\\OPN.mp4",
            "EPIC/en/KH1Movie/END.mp4",
            "STEAM/KH3D/KH3D_ReSource/movie/dt/end.mp4",
        ] {
            assert!(is_video_install_path(path), "{path}");
        }
        for path in [
            "KH1Movie/OPN.mp4",
            "STEAM/dt/KH1Movie/run.exe",
            "STEAM/dt/Recom.pkg",
            "Image/dt/KH1Movie/OPN.mp4",
        ] {
            assert!(!is_video_install_path(path), "{path}");
        }
    }
}
