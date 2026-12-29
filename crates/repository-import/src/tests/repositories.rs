//! Downloads and identifiers of repositories.

use url::Url;

use crate::error::ImportError;
use crate::git::{friendly_git_error, is_redirect_error, transfer_step};
use crate::identity::repository_id;
use crate::review::privileged_target;

#[test]
fn a_git_download_advances_with_the_objects_received() {
    assert_eq!(
        transfer_step(900, (0, 640), (0, 0)),
        ("receiving", 900, None)
    );
    assert_eq!(
        transfer_step(96_000_000, (320, 640), (0, 0)),
        ("receiving", 96_000_000, Some(192_000_000))
    );
    assert_eq!(
        transfer_step(213, (640, 640), (0, 0)),
        ("receiving", 213, Some(213))
    );
    assert_eq!(
        transfer_step(213, (640, 640), (5, 17)),
        ("extracting", 5, Some(17))
    );
    assert_eq!(transfer_step(0, (0, 0), (0, 0)), ("receiving", 0, None));
}

#[test]
fn scripts_are_identified_and_http_auth_errors_are_actionable() {
    assert!(privileged_target("scripts/KHFMDRP.lua"));
    assert!(privileged_target("plugin.DLL"));
    assert!(!privileged_target("remastered/audio.bin"));
    assert!(matches!(
        friendly_git_error(git2::Error::from_str(
            "request failed with status code: 401"
        )),
        ImportError::RepositoryUnavailable
    ));
}

#[test]
fn only_the_redirects_need_the_new_address() {
    let error = |class, message| {
        is_redirect_error(&git2::Error::new(
            git2::ErrorCode::GenericError,
            class,
            message,
        ))
    };
    let http = git2::ErrorClass::Http;
    assert!(error(http, "too many redirects or authentication replays"));
    assert!(!error(http, "request failed with status code: 500"));
    assert!(!error(
        git2::ErrorClass::Net,
        "cannot redirect from 'a' to 'b'"
    ));
}

#[test]
fn repository_ids_are_portable_and_stable() {
    let url = Url::parse("https://codeberg.org/Author/My-Mod.git").unwrap();
    assert_eq!(repository_id(&url), "external.codeberg.org.author.my-mod");
}
