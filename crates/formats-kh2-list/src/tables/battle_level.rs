//! How strong the enemies of each world are.

use serde::Deserialize;

use crate::bytes::put;
use crate::error::ListPatchError;
use crate::records::{RecordEdit, fields, patch_records};

const ENTRY_BYTES: usize = 32;

const PADDING_BYTES: usize = 5;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct BattleLevelEdit {
    id: i32,
    progress_flag: Option<i32>,
    #[serde(rename = "WorldZZ")]
    world_zz: Option<u8>,
    world_of_darkness: Option<u8>,
    twilight_town: Option<u8>,
    destiny_islands: Option<u8>,
    hollow_bastion: Option<u8>,
    beast_castle: Option<u8>,
    olympus_coliseum: Option<u8>,
    agrabah: Option<u8>,
    land_of_dragons: Option<u8>,
    hundred_acre_woods: Option<u8>,
    pride_lands: Option<u8>,
    atlantica: Option<u8>,
    disney_castle: Option<u8>,
    timeless_river: Option<u8>,
    halloween_town: Option<u8>,
    world_map: Option<u8>,
    port_royal: Option<u8>,
    space_paranoids: Option<u8>,
    the_world_that_never_was: Option<u8>,
    padding: Option<Vec<u8>>,
}

fields!(BattleLevelEdit {
    progress_flag: 4,
    world_zz: 8,
    world_of_darkness: 9,
    twilight_town: 10,
    destiny_islands: 11,
    hollow_bastion: 12,
    beast_castle: 13,
    olympus_coliseum: 14,
    agrabah: 15,
    land_of_dragons: 16,
    hundred_acre_woods: 17,
    pride_lands: 18,
    atlantica: 19,
    disney_castle: 20,
    timeless_river: 21,
    halloween_town: 22,
    world_map: 23,
    port_royal: 24,
    space_paranoids: 25,
    the_world_that_never_was: 26,
});

impl BattleLevelEdit {
    /// An empty padding is the same as none.
    fn padding(&self) -> Option<&[u8]> {
        self.padding
            .as_deref()
            .filter(|padding| !padding.is_empty())
    }
}

impl RecordEdit for BattleLevelEdit {
    type Key = i32;

    const NAME: &'static str = "battle-level";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidBattleLevelTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidBattleLevelPatch;

    fn key(&self) -> Self::Key {
        self.id
    }

    fn read_key(record: &[u8]) -> Self::Key {
        i32::from_le_bytes(record[..4].try_into().expect("four bytes"))
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        put(record, 0, Some(key));
    }

    fn check(&self) -> Result<(), String> {
        if self
            .padding()
            .is_some_and(|padding| padding.len() != PADDING_BYTES)
        {
            return Err(format!(
                "Padding must be empty or have {PADDING_BYTES} bytes"
            ));
        }
        Ok(())
    }

    fn changes_record(&self) -> bool {
        self.declares_any() || self.padding().is_some()
    }

    fn is_complete(&self) -> bool {
        self.declares_all()
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        self.write_fields(record);
        if let Some(padding) = self.padding() {
            record[27..].copy_from_slice(padding);
        }
        Ok(())
    }
}

/// Changes the levels. Records are chosen by `Id`, and a new one must declare every world.
pub fn patch_battle_level_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    patch_records::<BattleLevelEdit>(original, patch_yaml, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::write_u32;
    use crate::limits::{MAX_PATCH_BYTES, MAX_TABLE_BYTES};
    use crate::records::HEADER_BYTES;

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; HEADER_BYTES + ENTRY_BYTES * 2];
        write_u32(&mut bytes, 0, 1);
        write_u32(&mut bytes, 4, 2);
        bytes[8..12].copy_from_slice(&0_i32.to_le_bytes());
        bytes[12..16].copy_from_slice(&0x1099_i32.to_le_bytes());
        bytes[16..35].copy_from_slice(&(1_u8..=19).collect::<Vec<_>>());
        bytes[35..40].copy_from_slice(&[0xaa, 0xbb, 0xcc, 0xdd, 0xee]);
        bytes[40..44].copy_from_slice(&1_i32.to_le_bytes());
        bytes
    }

    const COMPLETE_FIELDS: &str = "ProgressFlag: 4097, WorldZZ: 1, WorldOfDarkness: 2, TwilightTown: 3, DestinyIslands: 4, HollowBastion: 5, BeastCastle: 6, OlympusColiseum: 7, Agrabah: 8, LandOfDragons: 9, HundredAcreWoods: 10, PrideLands: 11, Atlantica: 12, DisneyCastle: 13, TimelessRiver: 14, HalloweenTown: 15, WorldMap: 16, PortRoyal: 17, SpaceParanoids: 18, TheWorldThatNeverWas: 19";

    #[test]
    fn patches_existing_records_and_preserves_undeclared_bytes() {
        let original = fixture();
        let output = patch_battle_level_table(
            &original,
            b"- Id: 0\n  ProgressFlag: 0x1234\n  TwilightTown: 99\n  Padding: []\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(output.len(), original.len());
        assert_eq!(i32::from_le_bytes(output[12..16].try_into().unwrap()), 4660);
        assert_eq!(output[18], 99);
        assert_eq!(&output[16..18], &original[16..18]);
        assert_eq!(&output[35..40], &[0xaa, 0xbb, 0xcc, 0xdd, 0xee]);
    }

    #[test]
    fn appends_complete_new_records_in_id_order() {
        let yaml = format!(
            "- {{ Id: 4, {COMPLETE_FIELDS}, Padding: [1, 2, 3, 4, 5] }}\n- {{ Id: 3, {COMPLETE_FIELDS} }}\n"
        );
        let output = patch_battle_level_table(&fixture(), yaml.as_bytes(), &|| false).unwrap();
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 4);
        assert_eq!(i32::from_le_bytes(output[72..76].try_into().unwrap()), 3);
        assert_eq!(i32::from_le_bytes(output[104..108].try_into().unwrap()), 4);
        assert_eq!(&output[99..104], &[0, 0, 0, 0, 0]);
        assert_eq!(&output[131..136], &[1, 2, 3, 4, 5]);
    }

    #[test]
    fn rejects_invalid_inputs_and_observes_limits_and_cancellation() {
        let mut wrong_type = fixture();
        wrong_type[0] = 2;
        let mut duplicate = fixture();
        duplicate[40..44].copy_from_slice(&0_i32.to_le_bytes());
        let mut trailing = fixture();
        trailing.push(0);
        for invalid in [wrong_type, duplicate, fixture()[..71].to_vec(), trailing] {
            assert!(matches!(
                patch_battle_level_table(&invalid, b"- { Id: 0, TwilightTown: 2 }", &|| false),
                Err(ListPatchError::InvalidBattleLevelTable(_))
            ));
        }
        for yaml in [
            b"[]".as_slice(),
            b"- { Id: 0 }".as_slice(),
            b"- { Id: 0, Padding: [] }".as_slice(),
            b"- { Id: 3, TwilightTown: 2 }".as_slice(),
            b"- { Id: 0, TwilightTown: 2 }\n- { Id: 0, Agrabah: 3 }".as_slice(),
            b"- { Id: 0, Extra: 2 }".as_slice(),
            b"- { Id: 0, TwilightTown: 256 }".as_slice(),
            b"- { Id: 0, Padding: [1] }".as_slice(),
            b"- { Id: 0, Padding: [1, 2, 3, 4, 5, 6] }".as_slice(),
        ] {
            assert!(matches!(
                patch_battle_level_table(&fixture(), yaml, &|| false),
                Err(ListPatchError::InvalidBattleLevelPatch(_))
            ));
        }
        assert_eq!(
            patch_battle_level_table(&fixture(), b"- { Id: 0, TwilightTown: 2 }", &|| true),
            Err(ListPatchError::Cancelled)
        );
        assert_eq!(
            patch_battle_level_table(&vec![0; MAX_TABLE_BYTES + 1], b"[]", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_battle_level_table(&fixture(), &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
    }
}
