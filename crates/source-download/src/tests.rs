use super::*;
use crate::address::is_public_ip;
use crate::quarantine::store;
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
