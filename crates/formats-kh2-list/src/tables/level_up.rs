//! What each character gets when it goes up a level.

use serde::Deserialize;

use crate::bytes::{cancelled, put, read_u32, write_u16};
use crate::error::ListPatchError;
use crate::limits::{MAX_PATCH_BYTES, MAX_PATCH_ENTRIES};
use crate::patch::{UniqueMap, read_yaml};

const POINTER_COUNT: usize = 14;
const CHARACTER_COUNT: usize = 13;
const LEVEL_COUNT: usize = 99;
const ENTRY_BYTES: usize = 16;
const POINTER_TABLE_BYTES: usize = 8 + POINTER_COUNT * 4;
const CHARACTER_BLOCK_BYTES: usize = 4 + LEVEL_COUNT * ENTRY_BYTES;
const TABLE_BYTES: usize = POINTER_TABLE_BYTES + CHARACTER_COUNT * CHARACTER_BLOCK_BYTES;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
enum Character {
    #[serde(alias = "Roxas", alias = "SoraRoxas", alias = "Sora/Roxas")]
    Sora,
    Donald,
    Goofy,
    Mickey,
    Auron,
    #[serde(alias = "Ping", alias = "PingMulan", alias = "Ping/Mulan")]
    Mulan,
    Aladdin,
    #[serde(alias = "JackSparrow", alias = "Jack Sparrow")]
    Sparrow,
    #[serde(alias = "Biest")]
    Beast,
    #[serde(alias = "JackSkellington", alias = "Jack Skellington")]
    Jack,
    Simba,
    Tron,
    Riku,
}

impl Character {
    fn pointer_index(self) -> usize {
        match self {
            Self::Sora => 1,
            Self::Donald => 2,
            Self::Goofy => 3,
            Self::Mickey => 4,
            Self::Auron => 5,
            Self::Mulan => 6,
            Self::Aladdin => 7,
            Self::Sparrow => 8,
            Self::Beast => 9,
            Self::Jack => 10,
            Self::Simba => 11,
            Self::Tron => 12,
            Self::Riku => 13,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct LevelUpEdit {
    character: Option<Character>,
    level: Option<u16>,
    exp: Option<i32>,
    strength: Option<u8>,
    magic: Option<u8>,
    defense: Option<u8>,
    ap: Option<u8>,
    sword_ability: Option<u16>,
    shield_ability: Option<u16>,
    staff_ability: Option<u16>,
    padding: Option<u16>,
}

impl LevelUpEdit {
    fn changes_record(&self) -> bool {
        self.exp.is_some()
            || self.strength.is_some()
            || self.magic.is_some()
            || self.defense.is_some()
            || self.ap.is_some()
            || self.sword_ability.is_some()
            || self.shield_ability.is_some()
            || self.staff_ability.is_some()
            || self.padding.is_some()
    }
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    read_u32(bytes, offset)
}

fn validate_table(original: &[u8]) -> Result<(), ListPatchError> {
    if original.len() != TABLE_BYTES {
        return Err(ListPatchError::InvalidLevelUpTable(
            "expected the complete fixed-size table",
        ));
    }
    if u32_at(original, 0) != 2 {
        return Err(ListPatchError::InvalidLevelUpTable("unexpected file type"));
    }
    if u32_at(original, 4) as usize != POINTER_COUNT {
        return Err(ListPatchError::InvalidLevelUpTable(
            "expected fourteen character pointers",
        ));
    }
    if u32_at(original, 8) != 0 {
        return Err(ListPatchError::InvalidLevelUpTable(
            "reserved first pointer is not null",
        ));
    }
    for pointer_index in 1..POINTER_COUNT {
        let expected_offset = POINTER_TABLE_BYTES + (pointer_index - 1) * CHARACTER_BLOCK_BYTES;
        let expected_words = u32::try_from(expected_offset / 4)
            .map_err(|_| ListPatchError::InvalidLevelUpTable("pointer overflow"))?;
        if u32_at(original, 8 + pointer_index * 4) != expected_words {
            return Err(ListPatchError::InvalidLevelUpTable(
                "character blocks are not contiguous or ordered",
            ));
        }
        if u32_at(original, expected_offset) as usize != LEVEL_COUNT {
            return Err(ListPatchError::InvalidLevelUpTable(
                "character block does not contain 99 levels",
            ));
        }
    }
    Ok(())
}

type LevelUpPatch = UniqueMap<Character, UniqueMap<u16, LevelUpEdit>>;

/// Changes the levels of each character.
///
/// The file has a pointer for each character and records for levels 1 to 99. The first pointer
/// is always zero.
pub fn patch_level_up_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    cancelled(cancel)?;
    if original.len() > crate::limits::MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }
    if patch_yaml.len() > MAX_PATCH_BYTES {
        return Err(ListPatchError::PatchTooLarge);
    }
    validate_table(original)?;

    let patch: LevelUpPatch = read_yaml(patch_yaml, ListPatchError::InvalidLevelUpPatch)?;
    let edit_count = patch
        .0
        .values()
        .try_fold(0_usize, |count, edits| count.checked_add(edits.0.len()))
        .ok_or_else(|| ListPatchError::InvalidLevelUpPatch("too many edits".into()))?;
    if edit_count == 0 {
        return Err(ListPatchError::InvalidLevelUpPatch(
            "at least one level-up edit is required".into(),
        ));
    }
    if edit_count > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidLevelUpPatch(
            "too many level-up edits".into(),
        ));
    }

    for (character, edits) in &patch.0 {
        for (level, edit) in &edits.0 {
            cancelled(cancel)?;
            if !(1..=LEVEL_COUNT).contains(&usize::from(*level)) {
                return Err(ListPatchError::InvalidLevelUpPatch(format!(
                    "level {level} is outside the table of 99 levels"
                )));
            }
            if edit
                .character
                .is_some_and(|declared| declared != *character)
            {
                return Err(ListPatchError::InvalidLevelUpPatch(format!(
                    "level {level} Character does not match its group"
                )));
            }
            if edit.level.is_some_and(|declared| declared != *level) {
                return Err(ListPatchError::InvalidLevelUpPatch(format!(
                    "level {level} does not match its Level field"
                )));
            }
            if !edit.changes_record() {
                return Err(ListPatchError::InvalidLevelUpPatch(format!(
                    "level {level} does not change any field"
                )));
            }
        }
    }

    let mut output = original.to_vec();
    for (character, edits) in patch.0 {
        let block =
            POINTER_TABLE_BYTES + (character.pointer_index() - 1) * CHARACTER_BLOCK_BYTES + 4;
        for (level, edit) in edits.0 {
            cancelled(cancel)?;
            let offset = block + (usize::from(level) - 1) * ENTRY_BYTES;
            put(&mut output, offset, edit.exp);
            for (field_offset, value) in [
                (4, edit.strength),
                (5, edit.magic),
                (6, edit.defense),
                (7, edit.ap),
            ] {
                if let Some(value) = value {
                    output[offset + field_offset] = value;
                }
            }
            for (field_offset, value) in [
                (8, edit.sword_ability),
                (10, edit.shield_ability),
                (12, edit.staff_ability),
                (14, edit.padding),
            ] {
                if let Some(value) = value {
                    write_u16(&mut output, offset + field_offset, value);
                }
            }
        }
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; TABLE_BYTES];
        bytes[..4].copy_from_slice(&2_u32.to_le_bytes());
        bytes[4..8].copy_from_slice(&(POINTER_COUNT as u32).to_le_bytes());
        for pointer_index in 1..POINTER_COUNT {
            let block = POINTER_TABLE_BYTES + (pointer_index - 1) * CHARACTER_BLOCK_BYTES;
            bytes[8 + pointer_index * 4..12 + pointer_index * 4]
                .copy_from_slice(&((block / 4) as u32).to_le_bytes());
            bytes[block..block + 4].copy_from_slice(&(LEVEL_COUNT as u32).to_le_bytes());
            for record in 0..LEVEL_COUNT {
                let offset = block + 4 + record * ENTRY_BYTES;
                bytes[offset..offset + 4].copy_from_slice(
                    &((pointer_index as i32 * 100_000) + record as i32).to_le_bytes(),
                );
                bytes[offset + 4] = pointer_index as u8;
                bytes[offset + 5] = record as u8;
                bytes[offset + 14..offset + 16].copy_from_slice(&0xabcd_u16.to_le_bytes());
            }
        }
        bytes
    }

    #[test]
    fn patches_named_character_levels_and_preserves_undeclared_fields() {
        let original = fixture();
        let output = patch_level_up_table(
            &original,
            b"Sora:\n  2:\n    Character: Sora\n    Level: 2\n    Exp: 100\n    Strength: 7\n    SwordAbility: 577\nRiku:\n  99:\n    Magic: 9\n",
            &|| false,
        )
        .unwrap();
        let sora = POINTER_TABLE_BYTES + 4 + ENTRY_BYTES;
        assert_eq!(
            i32::from_le_bytes(output[sora..sora + 4].try_into().unwrap()),
            100
        );
        assert_eq!(output[sora + 4], 7);
        assert_eq!(output[sora + 5], original[sora + 5]);
        assert_eq!(
            u16::from_le_bytes(output[sora + 8..sora + 10].try_into().unwrap()),
            577
        );
        assert_eq!(
            &output[sora + 10..sora + 16],
            &original[sora + 10..sora + 16]
        );
        let riku = POINTER_TABLE_BYTES + 12 * CHARACTER_BLOCK_BYTES + 4 + 98 * ENTRY_BYTES;
        assert_eq!(output[riku + 5], 9);
        assert_eq!(output.len(), original.len());
    }

    #[test]
    fn accepts_documented_character_aliases() {
        let output = patch_level_up_table(
            &fixture(),
            b"PingMulan: { 1: { Character: Mulan, Ap: 8 } }\nJackSparrow: { 2: { Character: Sparrow, Defense: 4 } }\nJackSkellington: { 3: { Character: Jack, Magic: 5 } }\n",
            &|| false,
        )
        .unwrap();
        let mulan = POINTER_TABLE_BYTES + 5 * CHARACTER_BLOCK_BYTES + 4;
        let sparrow = POINTER_TABLE_BYTES + 7 * CHARACTER_BLOCK_BYTES + 4 + ENTRY_BYTES;
        let jack = POINTER_TABLE_BYTES + 9 * CHARACTER_BLOCK_BYTES + 4 + 2 * ENTRY_BYTES;
        assert_eq!(output[mulan + 7], 8);
        assert_eq!(output[sparrow + 6], 4);
        assert_eq!(output[jack + 5], 5);
    }

    #[test]
    fn rejects_invalid_layouts_without_output() {
        let mut wrong_type = fixture();
        wrong_type[0] = 3;
        let mut null = fixture();
        null[8..12].copy_from_slice(&1_u32.to_le_bytes());
        let mut pointer = fixture();
        pointer[12..16].copy_from_slice(&17_u32.to_le_bytes());
        let mut count = fixture();
        count[POINTER_TABLE_BYTES..POINTER_TABLE_BYTES + 4].copy_from_slice(&98_u32.to_le_bytes());
        let mut trailing = fixture();
        trailing.push(0);
        for invalid in [
            wrong_type,
            null,
            pointer,
            count,
            fixture()[..TABLE_BYTES - 1].to_vec(),
            trailing,
        ] {
            assert!(matches!(
                patch_level_up_table(&invalid, b"Sora: { 2: { Exp: 1 } }", &|| false),
                Err(ListPatchError::InvalidLevelUpTable(_))
            ));
        }
    }

    #[test]
    fn rejects_invalid_or_duplicate_edits_and_cancellation() {
        for yaml in [
            b"Sora: { 0: { Exp: 1 } }".as_slice(),
            b"Sora: { 100: { Exp: 1 } }".as_slice(),
            b"Sora: { 2: { Level: 3, Exp: 1 } }".as_slice(),
            b"Sora: { 2: { Character: Donald, Exp: 1 } }".as_slice(),
            b"Sora: { 2: { Character: Sora, Level: 2 } }".as_slice(),
            b"Sora:\n  2: { Exp: 1 }\n  2: { Exp: 2 }".as_slice(),
            b"Sora: { 2: { Exp: 1 } }\nRoxas: { 3: { Exp: 2 } }".as_slice(),
        ] {
            assert!(matches!(
                patch_level_up_table(&fixture(), yaml, &|| false),
                Err(ListPatchError::InvalidLevelUpPatch(_))
            ));
        }
        assert_eq!(
            patch_level_up_table(&fixture(), b"Sora: { 2: { Exp: 1 } }", &|| true),
            Err(ListPatchError::Cancelled)
        );
    }
}
