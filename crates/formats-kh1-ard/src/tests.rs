use super::*;
use crate::table::{ENTRY_COUNT, OFFSET_COUNT};

fn fixture() -> Vec<u8> {
    let mut bytes = vec![0xCC; 512];
    bytes[..4].copy_from_slice(&(ENTRY_COUNT as u32).to_le_bytes());
    let offsets: Vec<u32> = (0..OFFSET_COUNT)
        .map(|index| {
            if index <= 5 {
                160
            } else {
                224 + ((index - 6) * 8) as u32
            }
        })
        .collect();
    for (index, offset) in offsets.iter().enumerate() {
        bytes[4 + index * 4..8 + index * 4].copy_from_slice(&offset.to_le_bytes());
    }
    bytes[160..192].fill(0);
    bytes[160..168].copy_from_slice(b"old.mdls");
    bytes[192..224].fill(0);
    bytes[192..200].copy_from_slice(b"old.mset");
    bytes
}

#[test]
fn replaces_only_selected_fixed_slots() {
    let original = fixture();
    let patched =
        patch_resource_names(&original, b"0: hero.mdls\n1: hero.mset\n", &|| false).unwrap();
    assert_eq!(&patched[160..169], b"hero.mdls");
    assert_eq!(&patched[192..201], b"hero.mset");
    assert!(patched[169..192].iter().all(|byte| *byte == 0));
    assert_eq!(&patched[..160], &original[..160]);
    assert_eq!(&patched[224..], &original[224..]);
    assert_eq!(patched.len(), original.len());
}

#[test]
fn rejects_invalid_archive_and_patch_inputs() {
    assert!(matches!(
        patch_resource_names(b"short", b"0: name\n", &|| false),
        Err(ArdResourceError::Invalid(_))
    ));
    let original = fixture();
    for yaml in [
        b"2: outside\n".as_slice(),
        b"0: ''\n",
        b"0: caf\xC3\xA9\n",
        b"0: this_name_is_longer_than_thirty_one_ascii_bytes.bin\n",
        b"{}\n",
        b"0: one\n0: two\n",
    ] {
        assert!(patch_resource_names(&original, yaml, &|| false).is_err());
    }
}

#[test]
fn honours_cancellation_without_returning_partial_output() {
    assert_eq!(
        patch_resource_names(&fixture(), b"0: hero.mdls\n", &|| true),
        Err(ArdResourceError::Cancelled)
    );
}
