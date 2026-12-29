use super::*;
use crate::error::Result;
use crate::index::MAX_ENTRIES;
use crate::size::{padded, u32_at};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Seek, SeekFrom};
use tempfile::TempDir;

fn put(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn fixture() -> (Vec<u8>, Vec<u8>) {
    let mut bundle = vec![0; 176];
    put(&mut bundle, 0, 5);
    put(&mut bundle, 4, 2);
    put(&mut bundle, 8, u32::MAX);
    put(&mut bundle, 12, 0x12345678);
    for (i, (name, logical, size, code)) in
        [("voice.bin", 117, 3, u32::MAX), ("image.dds", 120, 17, 32)]
            .iter()
            .enumerate()
    {
        let at = 16 + i * 48;
        bundle[at..at + name.len()].copy_from_slice(name.as_bytes());
        put(&mut bundle, at + 32, *logical);
        put(&mut bundle, at + 36, 99 + i as u32);
        put(&mut bundle, at + 40, *size);
        put(&mut bundle, at + 44, *code);
    }
    bundle[112..128].fill(0xa3);
    bundle[128..144].fill(0xb4);
    bundle[144..176].fill(0xc5);
    let mut pkg = vec![0xda; 16];
    pkg.extend(&bundle);
    pkg.extend([0xdb; 16]);
    let next = pkg.len();
    pkg.extend(&bundle);
    pkg.extend([0xdc; 7]);
    // Directory order intentionally differs from physical order.
    let index = Index {
        entries: vec![
            IndexEntry {
                hash: path_hash("b.ard"),
                offset: next as u64,
                stored_size: 176,
                original_size: 5,
            },
            IndexEntry {
                hash: path_hash("a.ard"),
                offset: 16,
                stored_size: 176,
                original_size: 5,
            },
        ],
        package_size: pkg.len() as u64,
    };
    let mut hed = Vec::new();
    index.write(&mut hed).unwrap();
    (hed, pkg)
}
fn edit(temp: &TempDir, name: &str, bytes: &[u8]) -> Replacement {
    let path = temp.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    Replacement {
        name: name.into(),
        path,
        size: bytes.len() as u64,
        sha256: Sha256::digest(bytes).into(),
    }
}
fn base_edit(temp: &TempDir, name: &str, bytes: &[u8]) -> BaseReplacement {
    let path = temp.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    BaseReplacement {
        path,
        size: bytes.len() as u64,
        sha256: Sha256::digest(bytes).into(),
    }
}
fn read(hed: &[u8], pkg: &[u8]) -> Result<Index> {
    Index::read(&mut Cursor::new(hed), pkg.len() as u64)
}

struct ChunkedCursor {
    inner: Cursor<Vec<u8>>,
    maximum_read: usize,
}

impl Read for ChunkedCursor {
    fn read(&mut self, output: &mut [u8]) -> std::io::Result<usize> {
        let take = output.len().min(self.maximum_read);
        self.inner.read(&mut output[..take])
    }
}

impl Seek for ChunkedCursor {
    fn seek(&mut self, position: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(position)
    }
}

fn hex(value: &str) -> Vec<u8> {
    let (pairs, remainder) = value.as_bytes().as_chunks::<2>();
    assert!(remainder.is_empty(), "test vector must contain byte pairs");
    pairs
        .iter()
        .map(|pair| {
            let digit = |byte| match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => panic!("invalid test vector"),
            };
            (digit(pair[0]) << 4) | digit(pair[1])
        })
        .collect()
}

fn base_only(seed: &str, payload: &str) -> (Bundle, Cursor<Vec<u8>>) {
    let mut bytes = hex(seed);
    bytes.extend(hex(payload));
    let entry = IndexEntry {
        hash: [0; 16],
        offset: 0,
        stored_size: bytes.len() as u32,
        original_size: u32_at(&bytes, 0),
    };
    let mut package = Cursor::new(bytes);
    let bundle = Bundle::read(&mut package, &entry).unwrap();
    (bundle, package)
}

fn encoded_section(
    payload: &str,
    decoded_size: u32,
    storage_code: i32,
) -> (Bundle, Cursor<Vec<u8>>) {
    let payload = hex(payload);
    let mut bytes = vec![0; 80];
    put(&mut bytes, 0, 4);
    put(&mut bytes, 4, 1);
    put(&mut bytes, 8, (-2_i32) as u32);
    put(&mut bytes, 12, 0x7856_3412);
    bytes[16..27].copy_from_slice(b"fixture.bin");
    put(&mut bytes, 48, 68);
    put(&mut bytes, 52, 0x1122_3344);
    put(&mut bytes, 56, decoded_size);
    put(&mut bytes, 60, storage_code as u32);
    bytes[64..68].copy_from_slice(b"base");
    bytes[68..80].fill(0xcd);
    bytes.extend(payload);
    let entry = IndexEntry {
        hash: [0; 16],
        offset: 0,
        stored_size: bytes.len() as u32,
        original_size: 4,
    };
    let mut package = Cursor::new(bytes);
    let bundle = Bundle::read(&mut package, &entry).unwrap();
    (bundle, package)
}

#[test]
fn golden_metadata_reads_without_payload_and_hash_matches_known_vector() {
    let (hed, pkg) = fixture();
    let index = read(&hed, &pkg).unwrap();
    assert_eq!(index.find("a.ard"), Some(1));
    assert_eq!(index.find("A.ard"), None);
    assert_eq!(
        path_hash("abc"),
        [
            0x90, 0x01, 0x50, 0x98, 0x3c, 0xd2, 0x4f, 0xb0, 0xd6, 0x96, 0x3f, 0x7d, 0x28, 0xe1,
            0x7f, 0x72
        ]
    );
    let bundle = Bundle::read(&mut Cursor::new(&pkg), &index.entries[1]).unwrap();
    assert_eq!(bundle.base_offset, 128);
    assert_eq!(bundle.sections[0].physical_offset, 144);
    assert_eq!(bundle.sections[1].storage_code, 32);
    assert_eq!(bundle.sections[0].decoded_size, 3);
}

#[test]
fn replaces_one_section_preserving_every_untouched_span_and_directory_order() {
    let (hed, pkg) = fixture();
    let index = read(&hed, &pkg).unwrap();
    let temp = TempDir::new().unwrap();
    let edits = BTreeMap::from([(1, vec![edit(&temp, "voice.bin", &[0x5f; 20])])]);
    let mut out_hed = Cursor::new(Vec::new());
    let mut out_pkg = Cursor::new(Vec::new());
    let result = rebuild(
        &index,
        &mut Cursor::new(&pkg),
        &edits,
        &mut out_hed,
        &mut out_pkg,
        &mut |_, _| true,
    )
    .unwrap();
    let bytes = out_pkg.into_inner();
    assert_eq!(read(&out_hed.into_inner(), &bytes).unwrap(), result);
    assert_eq!(result.entries[0].hash, index.entries[0].hash);
    assert_eq!(result.entries[0].offset, index.entries[0].offset + 16);
    assert_eq!(result.entries[1].stored_size, 192);
    assert_eq!(&bytes[..32], &pkg[..32]); // gap + original encrypted-header seed
    assert_eq!(&bytes[128..144], &pkg[128..144]); // opaque base
    assert_eq!(&bytes[144..164], &[0x5f; 20]);
    assert_eq!(&bytes[164..176], &[0xcd; 12]);
    assert_eq!(&bytes[176..], &pkg[160..]); // entire rest: section, gap, bundle, tail
    let bundle = Bundle::read(&mut Cursor::new(bytes), &result.entries[1]).unwrap();
    assert_eq!(bundle.sections[0].storage_code, -2);
    assert_eq!(u32_at(&bundle.sections[1].record, 32), 137);
    assert_eq!(u32_at(&bundle.sections[0].record, 36), 99);
}

#[test]
fn replaces_complete_base_and_section_without_decoding_the_original() {
    let (hed, pkg) = fixture();
    let index = read(&hed, &pkg).unwrap();
    let temp = TempDir::new().unwrap();
    let base = vec![0x42; 20];
    let sections = BTreeMap::from([(1, vec![edit(&temp, "voice.bin", &[0x5f; 20])])]);
    let bases = BTreeMap::from([(1, base_edit(&temp, "base.bin", &base))]);
    let mut out_hed = Cursor::new(Vec::new());
    let mut out_pkg = Cursor::new(Vec::new());
    let result = rebuild_with_base(
        &index,
        &mut Cursor::new(&pkg),
        &sections,
        &bases,
        &mut out_hed,
        &mut out_pkg,
        &mut |_, _| true,
    )
    .unwrap();

    assert_eq!(result.entries[1].original_size, 20);
    assert_eq!(result.entries[1].stored_size, 208);
    assert_eq!(result.entries[0].offset, index.entries[0].offset + 32);
    let bytes = out_pkg.into_inner();
    assert_eq!(read(&out_hed.into_inner(), &bytes).unwrap(), result);
    assert_eq!(&bytes[128..148], &base);
    assert_eq!(&bytes[148..160], &[0xcd; 12]);
    assert_eq!(&bytes[160..180], &[0x5f; 20]);
    assert_eq!(&bytes[180..192], &[0xcd; 12]);
    assert_eq!(&bytes[192..224], &pkg[160..192]);
    let bundle = Bundle::read(&mut Cursor::new(bytes), &result.entries[1]).unwrap();
    assert_eq!(u32_at(&bundle.header, 0), 20);
    assert_eq!(u32_at(&bundle.header, 8) as i32, -2);
    assert_eq!(u32_at(&bundle.sections[0].record, 32), 132);
    assert_eq!(u32_at(&bundle.sections[1].record, 32), 152);
}

#[test]
fn shrink_and_zero_length_replacements_update_offsets_without_losing_padding() {
    for size in [0, 1, 16, 17, 32, 33] {
        let (hed, pkg) = fixture();
        let index = read(&hed, &pkg).unwrap();
        let temp = TempDir::new().unwrap();
        let edits = BTreeMap::from([(0, vec![edit(&temp, "image.dds", &vec![0x87; size])])]);
        let mut h = Cursor::new(Vec::new());
        let mut p = Cursor::new(Vec::new());
        let next = rebuild(
            &index,
            &mut Cursor::new(&pkg),
            &edits,
            &mut h,
            &mut p,
            &mut |_, _| true,
        )
        .unwrap();
        assert_eq!(
            p.get_ref().len() as u64,
            pkg.len() as u64 - 32 + padded(size as u64)
        );
        assert_eq!(&p.get_ref()[..208], &pkg[..208]);
        let bundle = Bundle::read(&mut p, &next.entries[0]).unwrap();
        assert_eq!(bundle.sections[1].decoded_size, size as u32);
    }
}

#[test]
fn rejects_truncation_overflow_overlap_duplicate_hash_and_excessive_counts() {
    let (hed, pkg) = fixture();
    for length in [0, 1, 15, 31, 33, 63] {
        assert!(read(&hed[..length], &pkg).is_err());
    }
    for offset in [u64::MAX, 17, pkg.len() as u64] {
        let mut h = hed.clone();
        h[16..24].copy_from_slice(&offset.to_le_bytes());
        assert!(read(&h, &pkg).is_err());
    }
    let mut overlap = hed.clone();
    overlap[16..24].copy_from_slice(&16u64.to_le_bytes());
    assert!(read(&overlap, &pkg).is_err());
    let mut duplicate = hed.clone();
    duplicate[..16].copy_from_slice(&hed[32..48]);
    assert!(read(&duplicate, &pkg).is_err());
    for value in [15, 17, u32::MAX] {
        let mut h = hed.clone();
        put(&mut h, 24, value);
        assert!(read(&h, &pkg).is_err());
    }
    assert!(
        Index::read(
            &mut Cursor::new(vec![0; (MAX_ENTRIES as usize + 1) * 32]),
            100
        )
        .is_err()
    );
    assert!(Index::read(&mut Cursor::new(&hed), MAX_PACKAGE + 1).is_err());
}

#[test]
fn rejects_invalid_descriptors_storage_and_logical_ranges() {
    let (hed, pkg) = fixture();
    let index = read(&hed, &pkg).unwrap();
    for (at, value) in [
        (16, 9),
        (20, 4097),
        (24, (-3i32) as u32),
        (64, 9999),
        (72, u32::MAX),
        (76, 15),
        (76, (-4i32) as u32),
        (112, 119),
    ] {
        let mut p = pkg.clone();
        put(&mut p, at, value);
        assert!(
            Bundle::read(&mut Cursor::new(p), &index.entries[1]).is_err(),
            "field {at} value {value}"
        );
    }
    let mut p = pkg.clone();
    p[32..64].fill(b'x');
    assert!(Bundle::read(&mut Cursor::new(p), &index.entries[1]).is_err());
    let mut p = pkg.clone();
    p[80..112].copy_from_slice(&pkg[32..64]);
    assert!(Bundle::read(&mut Cursor::new(p), &index.entries[1]).is_err());
    assert!(Bundle::read(&mut Cursor::new(&pkg[..100]), &index.entries[1]).is_err());
}

#[test]
fn missing_repeated_target_hash_mismatch_and_nonempty_output_fail() {
    let (hed, pkg) = fixture();
    let index = read(&hed, &pkg).unwrap();
    let temp = TempDir::new().unwrap();
    for edits in [
        BTreeMap::from([(3, vec![edit(&temp, "voice.bin", b"x")])]),
        BTreeMap::from([(1, vec![edit(&temp, "missing.bin", b"x")])]),
        BTreeMap::from([(
            1,
            vec![
                edit(&temp, "voice.bin", b"x"),
                edit(&temp, "voice.bin", b"x"),
            ],
        )]),
    ] {
        let mut h = Cursor::new(Vec::new());
        let mut p = Cursor::new(Vec::new());
        assert!(
            rebuild(
                &index,
                &mut Cursor::new(&pkg),
                &edits,
                &mut h,
                &mut p,
                &mut |_, _| true
            )
            .is_err()
        );
        assert!(p.get_ref().is_empty());
    }
    let mut replacement = edit(&temp, "voice.bin", b"x");
    replacement.sha256 = [0; 32];
    let edits = BTreeMap::from([(1, vec![replacement])]);
    assert!(matches!(
        rebuild(
            &index,
            &mut Cursor::new(&pkg),
            &edits,
            &mut Cursor::new(Vec::new()),
            &mut Cursor::new(Vec::new()),
            &mut |_, _| true
        ),
        Err(PackageError::Verification)
    ));
    assert!(
        rebuild(
            &index,
            &mut Cursor::new(&pkg),
            &edits,
            &mut Cursor::new(vec![1]),
            &mut Cursor::new(Vec::new()),
            &mut |_, _| true
        )
        .is_err()
    );
}

#[test]
fn cancellation_is_checked_at_each_streaming_boundary() {
    let (hed, pkg) = fixture();
    let index = read(&hed, &pkg).unwrap();
    let temp = TempDir::new().unwrap();
    let edits = BTreeMap::from([(1, vec![edit(&temp, "voice.bin", &vec![8; 600_000])])]);
    let mut total = 0;
    rebuild(
        &index,
        &mut Cursor::new(&pkg),
        &edits,
        &mut Cursor::new(Vec::new()),
        &mut Cursor::new(Vec::new()),
        &mut |_, _| {
            total += 1;
            true
        },
    )
    .unwrap();
    for stop in 0..total {
        let mut call = 0;
        let result = rebuild(
            &index,
            &mut Cursor::new(&pkg),
            &edits,
            &mut Cursor::new(Vec::new()),
            &mut Cursor::new(Vec::new()),
            &mut |_, _| {
                let proceed = call != stop;
                call += 1;
                proceed
            },
        );
        assert!(matches!(result, Err(PackageError::Cancelled)));
    }
}

#[test]
fn base_replacement_cancellation_is_checked_at_each_streaming_boundary() {
    let (hed, pkg) = fixture();
    let index = read(&hed, &pkg).unwrap();
    let temp = TempDir::new().unwrap();
    let bases = BTreeMap::from([(1, base_edit(&temp, "large-base.bin", &vec![7; 600_000]))]);
    let mut total = 0;
    rebuild_with_base(
        &index,
        &mut Cursor::new(&pkg),
        &BTreeMap::new(),
        &bases,
        &mut Cursor::new(Vec::new()),
        &mut Cursor::new(Vec::new()),
        &mut |_, _| {
            total += 1;
            true
        },
    )
    .unwrap();
    for stop in 0..total {
        let mut call = 0;
        let result = rebuild_with_base(
            &index,
            &mut Cursor::new(&pkg),
            &BTreeMap::new(),
            &bases,
            &mut Cursor::new(Vec::new()),
            &mut Cursor::new(Vec::new()),
            &mut |_, _| {
                let proceed = call != stop;
                call += 1;
                proceed
            },
        );
        assert!(matches!(result, Err(PackageError::Cancelled)));
    }
}

#[test]
fn copies_only_plaintext_base_with_decoded_length_and_cancellation() {
    let (hed, mut bytes) = fixture();
    put(&mut bytes, 16 + 8, u32::MAX - 1);
    let index = read(&hed, &bytes).unwrap();
    let mut package = Cursor::new(&bytes);
    let bundle = Bundle::read(&mut package, &index.entries()[1]).unwrap();
    assert_eq!(bundle.base_storage_code(), -2);
    assert_eq!(bundle.base_decoded_size(), 5);
    let mut output = Vec::new();
    bundle
        .copy_plaintext_base(&mut package, &mut output, &mut |_, _| true)
        .unwrap();
    assert_eq!(output, [0xa3; 5]);

    let mut output = Vec::new();
    assert!(matches!(
        bundle.copy_plaintext_base(&mut package, &mut output, &mut |_, _| false),
        Err(PackageError::Cancelled)
    ));
    assert!(output.is_empty());

    let encoded = Bundle::read(&mut package, &index.entries()[0]).unwrap();
    assert!(matches!(
        encoded.copy_plaintext_base(&mut package, &mut output, &mut |_, _| true),
        Err(PackageError::Invalid("base asset is not plaintext"))
    ));
}

#[test]
fn decodes_independent_encoded_and_compressed_base_vectors() {
    let (encoded, mut package) = base_only(
        "2400000000000000FFFFFFFF12345678",
        "4F027C501AF7C4162E3AB140707B7E9562097C151AF3D31E2435A140737C658E731E7D1BA75F67BF869908ADD8D8D037",
    );
    let expected = b"Independent encoded payload fixture.";
    let mut output = Vec::new();
    let digest = encoded
        .copy_decoded_base(&mut package, &mut output, &mut |_, _| true)
        .unwrap();
    assert_eq!(output, expected);
    let expected_digest: [u8; 32] = Sha256::digest(expected).into();
    assert_eq!(digest, expected_digest);

    let compressed_vector = "435B3C75B8397EFED7DD1F9CA6F5EF383EC4667C36D97ABCD746F38055B53F8B5218DA9C5635FACCD851C553EAE99BBD4E812DBEC2689E7B1F02AB7461F1DB4C";
    let (compressed, mut package) =
        base_only("1F030000000000004000000089ABCDEF", compressed_vector);
    let expected = "Independent compressed payload fixture. "
        .repeat(20)
        .trim()
        .as_bytes()
        .to_vec();
    assert_eq!(expected.len(), 799);
    let mut output = Vec::new();
    let digest = compressed
        .copy_decoded_base(&mut package, &mut output, &mut |_, _| true)
        .unwrap();
    assert_eq!(output, expected);
    let expected_digest: [u8; 32] = Sha256::digest(&expected).into();
    assert_eq!(digest, expected_digest);
}

#[test]
fn decodes_independent_encoded_remastered_section_vectors() {
    let encoded_vector = "0E999F90AEFC40424BBDB114F15A4EE434839E87BBFD0E4340B0AA50E65B03F5268E979ABFFD0E4047ABB141F15A0D48";
    let (bundle, mut package) = encoded_section(encoded_vector, 47, -1);
    let expected = b"Independent remastered encoded payload fixture.";
    let mut output = Vec::new();
    let digest = bundle
        .copy_decoded_section(&mut package, "fixture.bin", &mut output, &mut |_, _| true)
        .unwrap();
    assert_eq!(output, expected);
    assert_eq!(digest, <[u8; 32]>::from(Sha256::digest(expected)));

    let compressed_vector = "3F6B083995D0036EE3988CF9A86E0BCF8ABAD7DB97B4646B7F9B0BFBAE1769A869B9B6A4F6D182EAE79C8965CBF48FAD6EDAB1208D6932F31CC9A71DA00CE285474B26CD0E54E3EBE31E08F94EF2EE48";
    let (bundle, mut package) = encoded_section(compressed_vector, 815, 80);
    let expected = "Independent remastered compressed payload fixture. "
        .repeat(16)
        .trim()
        .as_bytes()
        .to_vec();
    let mut output = Vec::new();
    bundle
        .copy_decoded_section(&mut package, "fixture.bin", &mut output, &mut |_, _| true)
        .unwrap();
    assert_eq!(output, expected);
}

#[test]
fn remastered_section_decode_is_exact_bounded_and_cancelable() {
    let encoded_vector = "0E999F90AEFC40424BBDB114F15A4EE434839E87BBFD0E4340B0AA50E65B03F5268E979ABFFD0E4047ABB141F15A0D48";
    let (bundle, mut package) = encoded_section(encoded_vector, 47, -1);
    let mut output = Vec::new();
    assert!(matches!(
        bundle.copy_decoded_section(&mut package, "Fixture.bin", &mut output, &mut |_, _| true),
        Err(PackageError::Target)
    ));
    assert!(output.is_empty());
    assert!(matches!(
        bundle.copy_decoded_section(&mut package, "fixture.bin", &mut output, &mut |_, _| false),
        Err(PackageError::Cancelled)
    ));
    assert!(output.is_empty());

    let compressed_vector = "3F6B083995D0036EE3988CF9A86E0BCF8ABAD7DB97B4646B7F9B0BFBAE1769A869B9B6A4F6D182EAE79C8965CBF48FAD6EDAB1208D6932F31CC9A71DA00CE285474B26CD0E54E3EBE31E08F94EF2EE48";
    let (bundle, package) = encoded_section(compressed_vector, 815, 80);
    let mut package = ChunkedCursor {
        inner: package,
        maximum_read: 1,
    };
    let mut calls = 0;
    let mut output = Vec::new();
    assert!(matches!(
        bundle.copy_decoded_section(&mut package, "fixture.bin", &mut output, &mut |_, _| {
            calls += 1;
            calls < 8
        }),
        Err(PackageError::Cancelled)
    ));
    assert!(calls > 2);
    assert!(output.len() < 815);
}

#[test]
fn compressed_base_corruption_header_changes_and_cancellation_fail_closed() {
    const SEED: &str = "1F030000000000004000000089ABCDEF";
    const PAYLOAD: &str = "435B3C75B8397EFED7DD1F9CA6F5EF383EC4667C36D97ABCD746F38055B53F8B5218DA9C5635FACCD851C553EAE99BBD4E812DBEC2689E7B1F02AB7461F1DB4C";
    let (compressed, mut package) = base_only(SEED, PAYLOAD);
    let mut output = Vec::new();
    assert!(matches!(
        compressed.copy_decoded_base(&mut package, &mut output, &mut |_, _| false),
        Err(PackageError::Cancelled)
    ));
    assert!(output.is_empty());

    let (compressed, package) = base_only(SEED, PAYLOAD);
    let mut package = ChunkedCursor {
        inner: package,
        maximum_read: 1,
    };
    let mut calls = 0;
    let mut output = Vec::new();
    assert!(matches!(
        compressed.copy_decoded_base(&mut package, &mut output, &mut |_, _| {
            calls += 1;
            calls < 8
        }),
        Err(PackageError::Cancelled)
    ));
    assert!(calls > 2);
    assert!(output.len() < 799);

    let mut corrupt = hex(PAYLOAD);
    corrupt[24] ^= 0x80;
    let corrupt = corrupt
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<String>();
    let (compressed, mut package) = base_only(SEED, &corrupt);
    assert!(
        compressed
            .copy_decoded_base(&mut package, &mut Vec::new(), &mut |_, _| true)
            .is_err()
    );

    let mut wrong_size = hex(SEED);
    wrong_size[..4].copy_from_slice(&798_u32.to_le_bytes());
    let wrong_size = wrong_size
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<String>();
    let (compressed, mut package) = base_only(&wrong_size, PAYLOAD);
    assert!(
        compressed
            .copy_decoded_base(&mut package, &mut Vec::new(), &mut |_, _| true)
            .is_err()
    );
}

#[test]
fn the_bytes_that_fill_the_last_block_are_left_out() {
    // It has 815 bytes. Some files of the games have up to 15 more than their size.
    const PAYLOAD: &str = "3F6B083995D0036EE3988CF9A86E0BCF8ABAD7DB97B4646B7F9B0BFBAE1769A869B9B6A4F6D182EAE79C8965CBF48FAD6EDAB1208D6932F31CC9A71DA00CE285474B26CD0E54E3EBE31E08F94EF2EE48";
    let decode = |size| {
        let (bundle, mut package) = encoded_section(PAYLOAD, size, 80);
        let mut output = Vec::new();
        bundle
            .copy_decoded_section(&mut package, "fixture.bin", &mut output, &mut |_, _| true)
            .map(|digest| (output, digest))
    };
    let whole = "Independent remastered compressed payload fixture. ".repeat(16);
    let (output, digest) = decode(803).unwrap();
    assert_eq!(output, &whole.as_bytes()[..803]);
    assert_eq!(digest, <[u8; 32]>::from(Sha256::digest(&output)));
    for wrong in [800, 816] {
        assert!(decode(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn opaque_zero_span_records_are_preserved_but_cannot_be_targeted() {
    let (mut hed, pkg) = fixture();
    let mut empty = [0; 32];
    empty[..16].copy_from_slice(&path_hash("empty.ard"));
    empty[16..24].copy_from_slice(&192u64.to_le_bytes());
    put(&mut empty, 28, 0xfdfdfdfd); // observed opaque unused field; never interpreted
    hed.extend(empty);
    let index = read(&hed, &pkg).unwrap();
    assert!(Bundle::read(&mut Cursor::new(&pkg), &index.entries[2]).is_err());
    let temp = TempDir::new().unwrap();
    let edits = BTreeMap::from([(1, vec![edit(&temp, "voice.bin", &[6; 20])])]);
    let mut h = Cursor::new(Vec::new());
    let mut p = Cursor::new(Vec::new());
    let result = rebuild(
        &index,
        &mut Cursor::new(&pkg),
        &edits,
        &mut h,
        &mut p,
        &mut |_, _| true,
    )
    .unwrap();
    assert_eq!(result.entries[2].offset, 208);
    assert_eq!(result.entries[2].stored_size, 0);
    assert_eq!(result.entries[2].original_size, 0xfdfdfdfd);
    assert_eq!(read(h.get_ref(), p.get_ref()).unwrap(), result);
    let edits = BTreeMap::from([(2, vec![edit(&temp, "voice.bin", &[6; 20])])]);
    assert!(
        rebuild(
            &index,
            &mut Cursor::new(&pkg),
            &edits,
            &mut Cursor::new(Vec::new()),
            &mut Cursor::new(Vec::new()),
            &mut |_, _| true
        )
        .is_err()
    );
}

#[test]
fn a_section_name_can_have_spaces_but_never_leaves_its_folder_in_windows() {
    let read = |name: &[u8]| {
        let (hed, mut pkg) = fixture();
        let entry = read(&hed, &pkg).unwrap().entries[1].clone();
        let at = usize::try_from(entry.offset).unwrap() + 16;
        pkg[at..at + 32].fill(0);
        pkg[at..at + name.len()].copy_from_slice(name);
        Bundle::read(&mut Cursor::new(pkg), &entry).map(|bundle| bundle.sections[0].name.clone())
    };
    assert_eq!(read(b"earth shake_1.dds").unwrap(), "earth shake_1.dds");
    assert_eq!(read(b"se/obj/se502").unwrap(), "se/obj/se502");
    for name in [&b""[..], b"C:x", b"a\\b", b"a\nb", b"a\x7f"] {
        assert!(read(name).is_err(), "{name:?}");
    }
}
