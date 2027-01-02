//! Links of other pages that open the application: `moogle-workshop://add/owner/name`.
//!
//! Anybody can write one, so a link only shows a mod. Adding it is always up to the player.

use crate::github::checked_repository;
use std::sync::{Mutex, PoisonError};
use tauri::{AppHandle, Emitter, Manager, State, Url};
use tauri_plugin_deep_link::DeepLinkExt;

const ADD: &str = "moogle-workshop://add/";

/// The repository of the last link, until the interface asks for it.
#[derive(Default)]
pub struct Opened(Mutex<Option<String>>);

impl Opened {
    fn replace(&self, repository: Option<String>) -> Option<String> {
        let mut opened = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *opened, repository)
    }
}

fn repository(link: &str) -> Option<String> {
    let name = link.strip_prefix(ADD)?;
    let name = name.strip_suffix('/').unwrap_or(name);
    checked_repository(name).ok().map(str::to_owned)
}

fn keep(app: &AppHandle, links: &[Url]) {
    if let Some(repository) = links.iter().find_map(|link| repository(link.as_str())) {
        app.state::<Opened>().replace(Some(repository));
        // Without an interface yet, it asks when it is ready.
        let _ = app.emit("mod-link", ());
    }
}

/// Keeps the link that started the application, and the ones that come later.
pub fn listen(app: &AppHandle) {
    let links = app.deep_link();
    if let Ok(Some(opened)) = links.get_current() {
        keep(app, &opened);
    }
    let handle = app.clone();
    links.on_open_url(move |event| {
        keep(&handle, &event.urls());
        show_window(&handle);
    });
}

/// Tells the system that these links are for this copy. The one without an installer and the
/// `AppImage` have nobody else to do it. A development build must not take the place of the
/// copy that the player uses.
pub fn register(app: &AppHandle) {
    if cfg!(all(
        not(debug_assertions),
        any(target_os = "windows", target_os = "linux")
    )) {
        // Everything else works without the links.
        let _ = app.deep_link().register_all();
    }
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// The repository that a link asked to add. It is given only once.
#[tauri::command]
pub fn linked_mod(opened: State<'_, Opened>) -> Option<String> {
    opened.replace(None)
}

#[cfg(test)]
mod tests {
    use super::{Opened, repository};
    use tauri::Url;

    #[test]
    fn a_link_names_the_repository_of_a_mod() {
        for link in [
            "moogle-workshop://add/Sora/Halloween.Mod",
            "moogle-workshop://add/Sora/Halloween.Mod/",
        ] {
            let link = Url::parse(link).unwrap();
            assert_eq!(
                repository(link.as_str()).as_deref(),
                Some("Sora/Halloween.Mod")
            );
        }
    }

    #[test]
    fn other_links_do_nothing() {
        for link in [
            "moogle-workshop://add/",
            "moogle-workshop://add/Sora",
            "moogle-workshop://add/Sora/Mod/more",
            "moogle-workshop://add/Sora/Mod?play=1",
            "moogle-workshop://add/Sora/..%2F..",
            "moogle-workshop://remove/Sora/Mod",
            "https://github.com/Sora/Mod",
        ] {
            assert_eq!(repository(link), None, "{link}");
        }
    }

    #[test]
    fn a_link_is_given_only_once() {
        let opened = Opened::default();
        opened.replace(Some("Sora/First".into()));
        opened.replace(Some("Sora/Second".into()));
        assert_eq!(opened.replace(None).as_deref(), Some("Sora/Second"));
        assert_eq!(opened.replace(None), None);
    }
}
