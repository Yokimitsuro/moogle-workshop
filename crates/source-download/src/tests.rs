use super::*;
use crate::address::is_public_ip;
use crate::fetch::{question, read_pack};
use crate::quarantine::store;
use crate::repository::{read_head, repository_of};
use std::fs;
use std::io::Cursor;
use std::path::Path;

fn persist_reader(
    reader: Cursor<&[u8]>,
    source: &ReviewedSource,
    folder: &Path,
) -> Result<QuarantinedSource, DownloadError> {
    store(reader, source, folder, None, &|_, _| {})
}

#[test]
fn recognizes_supported_direct_formats() {
    let cases = [
        ("https://mods.example/test.khmod", SourceKind::Khmod),
        ("https://mods.example/test.PAK", SourceKind::UnrealPak),
        (
            "https://mods.example/test.kh1pcpatch",
            SourceKind::Kh1PcPatch,
        ),
        (
            "https://mods.example/test.kh2pcpatch",
            SourceKind::Kh2PcPatch,
        ),
        (
            "https://mods.example/test.compcpatch",
            SourceKind::ComPcPatch,
        ),
        (
            "https://mods.example/test.bbspcpatch",
            SourceKind::BbsPcPatch,
        ),
        (
            "https://mods.example/test.dddpcpatch",
            SourceKind::DddPcPatch,
        ),
        ("https://mods.example/test.days", SourceKind::DaysProject),
        (
            "https://mods.example/test.recoded",
            SourceKind::RecodedProject,
        ),
    ];
    for (url, expected) in cases {
        assert_eq!(review_source_url(url).expect("valid URL").kind, expected);
    }
}

#[test]
fn rejects_local_insecure_credentialed_and_unknown_urls() {
    for url in [
        "http://mods.example/test.pak",
        "https://localhost/test.pak",
        "https://127.0.0.1/test.pak",
        "https://[::1]/test.pak",
        "https://user:pass@mods.example/test.pak",
        "https://mods.example:8443/test.pak",
        "https://mods.example/test.zip",
    ] {
        assert!(review_source_url(url).is_err(), "accepted {url}");
    }
}

#[test]
fn content_is_named_by_hash_and_never_overwritten() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let review = review_source_url("https://mods.example/test.pak").expect("valid URL");
    let first = persist_reader(
        Cursor::new(&b"synthetic pak"[..]),
        &review,
        directory.path(),
    )
    .expect("first quarantine write");
    let second = persist_reader(
        Cursor::new(&b"synthetic pak"[..]),
        &review,
        directory.path(),
    )
    .expect("reused quarantine write");

    assert_eq!(first.sha256, second.sha256);
    assert_eq!(first.size, 13);
    assert!(!first.reused);
    assert!(second.reused);
    assert_eq!(
        fs::read(first.path).expect("stored content"),
        b"synthetic pak"
    );
}

#[test]
fn public_address_filter_blocks_reserved_ranges() {
    for ip in [
        "10.0.0.1",
        "100.64.0.1",
        "127.0.0.1",
        "169.254.1.1",
        "192.0.2.1",
        "198.51.100.1",
        "203.0.113.1",
        "::1",
        "fd00::1",
        "fe80::1",
        "2001:db8::1",
    ] {
        assert!(!is_public_ip(ip.parse().expect("valid IP")), "allowed {ip}");
    }
    assert!(is_public_ip("1.1.1.1".parse().expect("valid IP")));
    assert!(is_public_ip(
        "2606:4700:4700::1111".parse().expect("valid IP")
    ));
}

fn line(text: &str) -> String {
    format!("{:04x}{text}", text.len() + 4)
}

#[test]
fn the_last_commit_is_in_the_first_lines_of_the_answer() {
    let commit = "b1b3f9723831141a31a1a7252a213e216ea76e56";
    let service = line("# service=git-upload-pack\n");
    let head = line(&format!("{commit} HEAD\0symref=HEAD:refs/heads/main\n"));
    let branch = line(&format!("{} refs/heads/main\n", "a".repeat(40)));
    let read = |answer: String| read_head(answer.as_bytes());

    // The rest of the answer can be very long, and it is not needed.
    assert_eq!(
        read(format!("{service}0000{head}{branch}cut")).as_deref(),
        Some(commit)
    );
    let long = "c".repeat(64);
    let head_of_64 = line(&format!("{long} HEAD\0object-format=sha256\n"));
    assert_eq!(
        read(format!("{service}0000{head_of_64}")).as_deref(),
        Some(long.as_str())
    );

    let empty = line(&format!(
        "{} capabilities^{{}}\0agent=git\n",
        "0".repeat(40)
    ));
    for answer in [
        String::new(),
        "<!DOCTYPE html><html></html>".to_owned(),
        format!("{service}0000{empty}"),
        format!("{service}0000{branch}"),
        format!("{service}0000{}", &head[..30]),
        format!("{service}{head}"),
        format!("0000{head}"),
        format!("{service}00000001{head}"),
    ] {
        assert_eq!(read(answer.clone()), None, "{answer}");
    }
}

#[test]
fn repositories_that_cannot_be_asked_have_no_last_commit() {
    let repositories = [
        "http://github.com/author/mod",
        "https://127.0.0.1/author/mod",
        "https://localhost/author/mod",
        "not a url",
    ];
    assert_eq!(
        latest_commits(&repositories.map(str::to_owned)),
        vec![None; 4]
    );
    assert!(latest_commits(&[]).is_empty());
}

#[test]
fn the_new_address_of_a_repository_comes_from_its_answer() {
    let repository = |answer: &str| repository_of(&answer.parse().unwrap()).map(String::from);
    assert_eq!(
        repository("https://example.org/Team/New-Name/info/refs?service=git-upload-pack"),
        Some("https://example.org/Team/New-Name".to_owned())
    );
    assert_eq!(repository("https://example.org/login"), None);
}

#[test]
fn a_question_has_the_length_of_each_line() {
    assert_eq!(
        question(&["want abc", "deepen 1"]),
        "0012command=fetch\n001eagent=Moogle-Workshop/0.1\n0001\
         0010no-progress\n000eofs-delta\n000dwant abc\n000ddeepen 1\n0009done\n0000"
    );
}

#[test]
fn a_pack_is_taken_out_of_the_answer() {
    let read = |answer: &str| {
        let mut pack = Vec::new();
        read_pack(answer.as_bytes(), &mut pack)
            .ok()
            .map(|()| String::from_utf8(pack).unwrap())
    };
    let start = "0011shallow-info\n000dshallow \n0001000dpackfile\n";
    let answer = |end: &str| format!("{start}{end}");
    assert_eq!(
        read(&answer("0008\u{1}PAC0009\u{2}wait0006\u{1}K0000")),
        Some("PACK".to_owned())
    );
    // An error of the server, an answer that is cut, and one without a pack.
    assert_eq!(read(&answer("0008\u{1}PAC0008\u{3}bad0000")), None);
    assert_eq!(read(&answer("0008\u{1}PAC")), None);
    assert_eq!(read("000dERR nope\n0000"), None);
}
