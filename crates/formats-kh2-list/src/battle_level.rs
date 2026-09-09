use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u32,
};
use serde::Deserialize;
use std::collections::{BTreeMap, btree_map::Entry};

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 32;
const WORLD_BYTES: usize = 19;
const PADDING_BYTES: usize = 5;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct BattleLevelEdit {
    id: i32,
    #[serde(default)]
    progress_flag: Option<i32>,
    #[serde(default, rename = "WorldZZ")]
    world_zz: Option<u8>,
    #[serde(default)]
    world_of_darkness: Option<u8>,
    #[serde(default)]
    twilight_town: Option<u8>,
    #[serde(default)]
    destiny_islands: Option<u8>,
    #[serde(default)]
    hollow_bastion: Option<u8>,
    #[serde(default)]
    beast_castle: Option<u8>,
    #[serde(default)]
    olympus_coliseum: Option<u8>,
    #[serde(default)]
    agrabah: Option<u8>,
    #[serde(default)]
    land_of_dragons: Option<u8>,
    #[serde(default)]
    hundred_acre_woods: Option<u8>,
    #[serde(default)]
    pride_lands: Option<u8>,
    #[serde(default)]
    atlantica: Option<u8>,
    #[serde(default)]
    disney_castle: Option<u8>,
    #[serde(default)]
    timeless_river: Option<u8>,
    #[serde(default)]
    halloween_town: Option<u8>,
    #[serde(default)]
    world_map: Option<u8>,
    #[serde(default)]
    port_royal: Option<u8>,
    #[serde(default)]
    space_paranoids: Option<u8>,
    #[serde(default)]
    the_world_that_never_was: Option<u8>,
    #[serde(default)]
    padding: Option<Vec<u8>>,
}

impl BattleLevelEdit {
    fn worlds(&self) -> [Option<u8>; WORLD_BYTES] {
        [
            self.world_zz,
            self.world_of_darkness,
            self.twilight_town,
            self.destiny_islands,
            self.hollow_bastion,
            self.beast_castle,
            self.olympus_coliseum,
            self.agrabah,
            self.land_of_dragons,
            self.hundred_acre_woods,
            self.pride_lands,
            self.atlantica,
            self.disney_castle,
            self.timeless_river,
            self.halloween_town,
            self.world_map,
            self.port_royal,
            self.space_paranoids,
            self.the_world_that_never_was,
        ]
    }

    fn changes_record(&self) -> bool {
        self.progress_flag.is_some()
            || self.worlds().iter().any(Option::is_some)
            || self
                .padding
                .as_ref()
                .is_some_and(|padding| !padding.is_empty())
    }

    fn is_complete(&self) -> bool {
        self.progress_flag.is_some() && self.worlds().iter().all(Option::is_some)
    }

    fn validate_padding(&self) -> Result<(), ListPatchError> {
        if self
            .padding
            .as_ref()
            .is_some_and(|padding| !padding.is_empty() && padding.len() != PADDING_BYTES)
        {
            return Err(ListPatchError::InvalidBattleLevelPatch(format!(
                "battle-level {} padding must be empty or contain exactly five bytes",
                self.id
            )));
        }
        Ok(())
    }
}

/// Applies bounded partial edits to the documented KH2 world battle-level table.
///
/// Existing records retain their order, padding, and undeclared fields. A new
/// ID must declare the progress flag and every world level; it is appended in
/// ascending ID order with zero padding unless five padding bytes are supplied.
pub fn patch_battle_level_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    cancelled(cancel)?;
    if original.len() > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }
    if patch_yaml.len() > MAX_PATCH_BYTES {
        return Err(ListPatchError::PatchTooLarge);
    }
    if original.len() < HEADER_BYTES {
        return Err(ListPatchError::InvalidBattleLevelTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 1 {
        return Err(ListPatchError::InvalidBattleLevelTable(
            "unexpected file type",
        ));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidBattleLevelTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidBattleLevelTable(
            "entry count or trailing data",
        ));
    }

    let edits: Vec<BattleLevelEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidBattleLevelPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidBattleLevelPatch(
            "at least one battle-level edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidBattleLevelPatch(
            "too many battle-level edits".into(),
        ));
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let id = i32::from_le_bytes(original[offset..offset + 4].try_into().expect("record"));
        if offsets.insert(id, offset).is_some() {
            return Err(ListPatchError::InvalidBattleLevelTable(
                "duplicate battle-level id",
            ));
        }
    }

    let mut patch_ids = BTreeMap::new();
    for edit in edits {
        cancelled(cancel)?;
        edit.validate_padding()?;
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidBattleLevelPatch(format!(
                "battle-level {} does not change any field",
                edit.id
            )));
        }
        if !offsets.contains_key(&edit.id) && !edit.is_complete() {
            return Err(ListPatchError::InvalidBattleLevelPatch(format!(
                "new battle-level {} must declare the progress flag and every world",
                edit.id
            )));
        }
        let id = edit.id;
        if patch_ids.insert(id, edit).is_some() {
            return Err(ListPatchError::InvalidBattleLevelPatch(format!(
                "duplicate battle-level id {id}"
            )));
        }
    }

    let added = patch_ids
        .keys()
        .filter(|id| !offsets.contains_key(id))
        .count();
    let output_count = count
        .checked_add(added)
        .ok_or(ListPatchError::InvalidBattleLevelTable("count overflow"))?;
    let output_len = output_count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::TableTooLarge)?;
    if output_count > u32::MAX as usize || output_len > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = vec![0_u8; output_len];
    output[..original.len()].copy_from_slice(original);
    write_u32(&mut output, 4, output_count as u32);
    let mut next = original.len();
    for id in patch_ids.keys() {
        if let Entry::Vacant(entry) = offsets.entry(*id) {
            output[next..next + 4].copy_from_slice(&id.to_le_bytes());
            entry.insert(next);
            next += ENTRY_BYTES;
        }
    }

    for (id, edit) in patch_ids {
        cancelled(cancel)?;
        let offset = offsets[&id];
        if let Some(progress_flag) = edit.progress_flag {
            output[offset + 4..offset + 8].copy_from_slice(&progress_flag.to_le_bytes());
        }
        for (world_index, value) in edit.worlds().into_iter().enumerate() {
            if let Some(value) = value {
                output[offset + 8 + world_index] = value;
            }
        }
        if let Some(padding) = edit.padding.filter(|padding| !padding.is_empty()) {
            output[offset + 27..offset + ENTRY_BYTES].copy_from_slice(&padding);
        }
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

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
