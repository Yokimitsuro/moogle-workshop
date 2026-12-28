//! What the enemies drop.

use serde::Deserialize;

use crate::bytes::{read_u16, write_u16};
use crate::error::ListPatchError;
use crate::records::{RecordEdit, fields, patch_records};

const ENTRY_BYTES: usize = 24;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct PrizeEdit {
    id: u16,
    small_hp_orbs: Option<u8>,
    big_hp_orbs: Option<u8>,
    big_money_orbs: Option<u8>,
    medium_money_orbs: Option<u8>,
    small_money_orbs: Option<u8>,
    small_mp_orbs: Option<u8>,
    big_mp_orbs: Option<u8>,
    small_drive_orbs: Option<u8>,
    big_drive_orbs: Option<u8>,
    item1: Option<u16>,
    item1_percentage: Option<i16>,
    item2: Option<u16>,
    item2_percentage: Option<i16>,
    item3: Option<u16>,
    item3_percentage: Option<i16>,
}

fields!(PrizeEdit {
    small_hp_orbs: 2,
    big_hp_orbs: 3,
    big_money_orbs: 4,
    medium_money_orbs: 5,
    small_money_orbs: 6,
    small_mp_orbs: 7,
    big_mp_orbs: 8,
    small_drive_orbs: 9,
    big_drive_orbs: 10,
    item1: 12,
    item1_percentage: 14,
    item2: 16,
    item2_percentage: 18,
    item3: 20,
    item3_percentage: 22,
});

impl RecordEdit for PrizeEdit {
    type Key = u16;

    const NAME: &'static str = "prize";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const FILE_TYPE: u32 = 2;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidPrizeTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidPrizePatch;

    fn key(&self) -> Self::Key {
        self.id
    }

    fn read_key(record: &[u8]) -> Self::Key {
        read_u16(record, 0)
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        write_u16(record, 0, key);
    }

    fn changes_record(&self) -> bool {
        self.declares_any()
    }

    fn is_complete(&self) -> bool {
        self.declares_all()
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        self.write_fields(record);
        Ok(())
    }
}

/// Changes the prizes. Records are chosen by `Id`.
pub fn patch_prize_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    patch_records::<PrizeEdit>(original, patch_yaml, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::write_u32;
    use crate::limits::{MAX_PATCH_BYTES, MAX_TABLE_BYTES};
    use crate::records::HEADER_BYTES;

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_BYTES + ENTRY_BYTES * 2];
        write_u32(&mut bytes, 0, 2);
        write_u32(&mut bytes, 4, 2);
        write_u16(&mut bytes, 8, 1);
        bytes[10..19].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8, 9]);
        bytes[19] = 0xaa;
        write_u16(&mut bytes, 20, 100);
        bytes[22..24].copy_from_slice(&25_i16.to_le_bytes());
        write_u16(&mut bytes, 24, 101);
        bytes[26..28].copy_from_slice(&50_i16.to_le_bytes());
        write_u16(&mut bytes, 28, 102);
        bytes[30..32].copy_from_slice(&75_i16.to_le_bytes());
        write_u16(&mut bytes, 32, 2);
        bytes
    }

    #[test]
    fn patches_existing_records_and_preserves_undeclared_bytes() {
        let original = fixture();
        let output = patch_prize_table(
            &original,
            b"- Id: 1\n  BigHpOrbs: 20\n  Item2: 999\n  Item3Percentage: -5\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(output.len(), original.len());
        assert_eq!(output[11], 20);
        assert_eq!(u16::from_le_bytes(output[24..26].try_into().unwrap()), 999);
        assert_eq!(i16::from_le_bytes(output[30..32].try_into().unwrap()), -5);
        assert_eq!(output[19], 0xaa);
        assert_eq!(&output[10..11], &original[10..11]);
    }

    #[test]
    fn appends_complete_new_records_in_id_order() {
        const FIELDS: &str = "SmallHpOrbs: 1, BigHpOrbs: 2, BigMoneyOrbs: 3, MediumMoneyOrbs: 4, SmallMoneyOrbs: 5, SmallMpOrbs: 6, BigMpOrbs: 7, SmallDriveOrbs: 8, BigDriveOrbs: 9, Item1: 10, Item1Percentage: 11, Item2: 12, Item2Percentage: 13, Item3: 14, Item3Percentage: 15";
        let yaml = format!("- {{ Id: 4, {FIELDS} }}\n- {{ Id: 3, {FIELDS} }}\n");
        let output = patch_prize_table(&fixture(), yaml.as_bytes(), &|| false).unwrap();
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 4);
        assert_eq!(u16::from_le_bytes(output[56..58].try_into().unwrap()), 3);
        assert_eq!(u16::from_le_bytes(output[80..82].try_into().unwrap()), 4);
        assert_eq!(output[67], 0);
    }

    #[test]
    fn rejects_invalid_inputs_and_observes_limits_and_cancellation() {
        let mut wrong_type = fixture();
        wrong_type[0] = 1;
        let mut duplicate = fixture();
        duplicate[32..34].copy_from_slice(&1_u16.to_le_bytes());
        let mut trailing = fixture();
        trailing.push(0);
        for invalid in [wrong_type, duplicate, fixture()[..55].to_vec(), trailing] {
            assert!(matches!(
                patch_prize_table(&invalid, b"- { Id: 1, BigHpOrbs: 2 }", &|| false),
                Err(ListPatchError::InvalidPrizeTable(_))
            ));
        }
        for yaml in [
            b"[]".as_slice(),
            b"- { Id: 1 }".as_slice(),
            b"- { Id: 3, BigHpOrbs: 2 }".as_slice(),
            b"- { Id: 1, BigHpOrbs: 2 }\n- { Id: 1, Item1: 3 }".as_slice(),
            b"- { Id: 1, Extra: 2 }".as_slice(),
            b"- { Id: 1, BigHpOrbs: 256 }".as_slice(),
        ] {
            assert!(matches!(
                patch_prize_table(&fixture(), yaml, &|| false),
                Err(ListPatchError::InvalidPrizePatch(_))
            ));
        }
        assert_eq!(
            patch_prize_table(&fixture(), b"- { Id: 1, BigHpOrbs: 2 }", &|| true),
            Err(ListPatchError::Cancelled)
        );
        assert_eq!(
            patch_prize_table(&vec![0; MAX_TABLE_BYTES + 1], b"[]", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_prize_table(&fixture(), &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
    }
}
