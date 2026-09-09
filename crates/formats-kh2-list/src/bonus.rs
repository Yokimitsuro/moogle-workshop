use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::{BTreeMap, btree_map::Entry};
use std::fmt;

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 16;
const MAX_DESCRIPTION_BYTES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
enum Character {
    Sora,
    Donald,
    Goofy,
    Mickey,
    Auron,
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
    Roxas,
    Ping,
}

impl Character {
    fn id(self) -> u8 {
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
            Self::Roxas => 14,
            Self::Ping => 15,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct BonusEdit {
    #[serde(default)]
    reward_id: Option<u8>,
    #[serde(default)]
    character_id: Option<u8>,
    #[serde(default)]
    hp_increase: Option<u8>,
    #[serde(default)]
    mp_increase: Option<u8>,
    #[serde(default)]
    drive_gauge_upgrade: Option<u8>,
    #[serde(default)]
    item_slot_upgrade: Option<u8>,
    #[serde(default)]
    accessory_slot_upgrade: Option<u8>,
    #[serde(default)]
    armor_slot_upgrade: Option<u8>,
    #[serde(default)]
    bonus_item1: Option<u16>,
    #[serde(default)]
    bonus_item2: Option<u16>,
    #[serde(default)]
    unknown0c: Option<i32>,
    #[serde(default)]
    description: Option<String>,
}

impl BonusEdit {
    fn changes_record(&self) -> bool {
        self.hp_increase.is_some()
            || self.mp_increase.is_some()
            || self.drive_gauge_upgrade.is_some()
            || self.item_slot_upgrade.is_some()
            || self.accessory_slot_upgrade.is_some()
            || self.armor_slot_upgrade.is_some()
            || self.bonus_item1.is_some()
            || self.bonus_item2.is_some()
            || self.unknown0c.is_some()
    }

    fn is_complete(&self) -> bool {
        self.hp_increase.is_some()
            && self.mp_increase.is_some()
            && self.drive_gauge_upgrade.is_some()
            && self.item_slot_upgrade.is_some()
            && self.accessory_slot_upgrade.is_some()
            && self.armor_slot_upgrade.is_some()
            && self.bonus_item1.is_some()
            && self.bonus_item2.is_some()
            && self.unknown0c.is_some()
    }
}

struct CharacterEdits(BTreeMap<Character, BonusEdit>);

impl<'de> Deserialize<'de> for CharacterEdits {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct CharacterVisitor;

        impl<'de> Visitor<'de> for CharacterVisitor {
            type Value = CharacterEdits;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping from character names to bonus records")
            }

            fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut edits = BTreeMap::new();
                while let Some((character, edit)) = map.next_entry::<Character, BonusEdit>()? {
                    if edits.insert(character, edit).is_some() {
                        return Err(serde::de::Error::custom("duplicate bonus character"));
                    }
                }
                Ok(CharacterEdits(edits))
            }
        }

        deserializer.deserialize_map(CharacterVisitor)
    }
}

struct BonusPatch(BTreeMap<u8, CharacterEdits>);

impl<'de> Deserialize<'de> for BonusPatch {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct PatchVisitor;

        impl<'de> Visitor<'de> for PatchVisitor {
            type Value = BonusPatch;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping from reward ids to character bonus records")
            }

            fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut rewards = BTreeMap::new();
                while let Some((reward_id, edits)) = map.next_entry::<u8, CharacterEdits>()? {
                    if rewards.insert(reward_id, edits).is_some() {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate reward id {reward_id}"
                        )));
                    }
                }
                Ok(BonusPatch(rewards))
            }
        }

        deserializer.deserialize_map(PatchVisitor)
    }
}

/// Applies bounded partial edits to the documented KH2 event-bonus table.
///
/// Existing `(RewardId, CharacterId)` records retain their order and undeclared
/// fields. Complete new records append in deterministic reward and character
/// order. The display-only `Description` field is accepted but never stored.
pub fn patch_bonus_table(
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
        return Err(ListPatchError::InvalidBonusTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 2 {
        return Err(ListPatchError::InvalidBonusTable("unexpected file type"));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidBonusTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidBonusTable(
            "entry count or trailing data",
        ));
    }

    let patch: BonusPatch = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidBonusPatch(error.to_string()))?;
    let edit_count = patch
        .0
        .values()
        .try_fold(0_usize, |total, edits| total.checked_add(edits.0.len()))
        .ok_or_else(|| ListPatchError::InvalidBonusPatch("too many bonus edits".into()))?;
    if edit_count == 0 {
        return Err(ListPatchError::InvalidBonusPatch(
            "at least one bonus edit is required".into(),
        ));
    }
    if edit_count > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidBonusPatch(
            "too many bonus edits".into(),
        ));
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let identity = (original[offset], original[offset + 1]);
        if offsets.insert(identity, offset).is_some() {
            return Err(ListPatchError::InvalidBonusTable(
                "duplicate RewardId/CharacterId identity",
            ));
        }
    }

    let mut edits = Vec::with_capacity(edit_count);
    for (reward_id, characters) in patch.0 {
        for (character, edit) in characters.0 {
            cancelled(cancel)?;
            let identity = (reward_id, character.id());
            if edit.reward_id.is_some_and(|declared| declared != reward_id) {
                return Err(ListPatchError::InvalidBonusPatch(format!(
                    "reward {reward_id} does not match its RewardId field"
                )));
            }
            if edit
                .character_id
                .is_some_and(|declared| declared != character.id())
            {
                return Err(ListPatchError::InvalidBonusPatch(format!(
                    "reward {reward_id} character {character:?} does not match CharacterId {}",
                    character.id()
                )));
            }
            if edit
                .description
                .as_ref()
                .is_some_and(|value| value.len() > MAX_DESCRIPTION_BYTES)
            {
                return Err(ListPatchError::InvalidBonusPatch(format!(
                    "reward {reward_id} description is too large"
                )));
            }
            if !edit.changes_record() {
                return Err(ListPatchError::InvalidBonusPatch(format!(
                    "reward {reward_id} character {character:?} does not change any field"
                )));
            }
            if !offsets.contains_key(&identity) && !edit.is_complete() {
                return Err(ListPatchError::InvalidBonusPatch(format!(
                    "new reward {reward_id} character {character:?} must declare every numeric field"
                )));
            }
            edits.push((identity, edit));
        }
    }

    let added = edits
        .iter()
        .filter(|(identity, _)| !offsets.contains_key(identity))
        .count();
    let output_count = count
        .checked_add(added)
        .ok_or(ListPatchError::InvalidBonusTable("count overflow"))?;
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
    for (identity, _) in &edits {
        if let Entry::Vacant(entry) = offsets.entry(*identity) {
            output[next] = identity.0;
            output[next + 1] = identity.1;
            entry.insert(next);
            next += ENTRY_BYTES;
        }
    }

    for (identity, edit) in edits {
        cancelled(cancel)?;
        let offset = offsets[&identity];
        for (field_offset, value) in [
            (2, edit.hp_increase),
            (3, edit.mp_increase),
            (4, edit.drive_gauge_upgrade),
            (5, edit.item_slot_upgrade),
            (6, edit.accessory_slot_upgrade),
            (7, edit.armor_slot_upgrade),
        ] {
            if let Some(value) = value {
                output[offset + field_offset] = value;
            }
        }
        if let Some(value) = edit.bonus_item1 {
            write_u16(&mut output, offset + 8, value);
        }
        if let Some(value) = edit.bonus_item2 {
            write_u16(&mut output, offset + 10, value);
        }
        if let Some(value) = edit.unknown0c {
            output[offset + 12..offset + 16].copy_from_slice(&value.to_le_bytes());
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
        write_u32(&mut bytes, 0, 2);
        write_u32(&mut bytes, 4, 2);
        bytes[8..24].copy_from_slice(&[
            2, 1, 10, 11, 12, 13, 14, 15, 0x34, 0x12, 0x78, 0x56, 1, 2, 3, 4,
        ]);
        bytes[24..40].copy_from_slice(&[
            2, 2, 20, 21, 22, 23, 24, 25, 0x11, 0x11, 0x22, 0x22, 5, 6, 7, 8,
        ]);
        bytes
    }

    #[test]
    fn patches_existing_records_and_preserves_undeclared_fields() {
        let original = fixture();
        let output = patch_bonus_table(
            &original,
            b"2:\n  Sora:\n    RewardId: 2\n    CharacterId: 1\n    HpIncrease: 30\n    BonusItem1: 99\n    Description: Display only\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(output.len(), original.len());
        assert_eq!(output[10], 30);
        assert_eq!(u16::from_le_bytes(output[16..18].try_into().unwrap()), 99);
        assert_eq!(&output[11..16], &original[11..16]);
        assert_eq!(&output[18..], &original[18..]);
    }

    #[test]
    fn appends_complete_new_records_in_deterministic_order() {
        let output = patch_bonus_table(
            &fixture(),
            b"3:\n  Goofy: { RewardId: 3, CharacterId: 3, HpIncrease: 1, MpIncrease: 2, DriveGaugeUpgrade: 3, ItemSlotUpgrade: 4, AccessorySlotUpgrade: 5, ArmorSlotUpgrade: 6, BonusItem1: 7, BonusItem2: 8, Unknown0c: 9 }\n  Donald: { RewardId: 3, CharacterId: 2, HpIncrease: 10, MpIncrease: 11, DriveGaugeUpgrade: 12, ItemSlotUpgrade: 13, AccessorySlotUpgrade: 14, ArmorSlotUpgrade: 15, BonusItem1: 16, BonusItem2: 17, Unknown0c: 18 }\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 4);
        assert_eq!(&output[40..42], &[3, 2]);
        assert_eq!(&output[56..58], &[3, 3]);
        assert_eq!(u16::from_le_bytes(output[48..50].try_into().unwrap()), 16);
        assert_eq!(i32::from_le_bytes(output[68..72].try_into().unwrap()), 9);
    }

    #[test]
    fn accepts_documented_character_names() {
        let output = patch_bonus_table(
            &fixture(),
            b"2:\n  Sora: { HpIncrease: 31 }\n  Donald: { MpIncrease: 32 }\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(output[10], 31);
        assert_eq!(output[27], 32);
    }

    #[test]
    fn rejects_invalid_tables_and_edits_without_output() {
        let mut wrong_type = fixture();
        wrong_type[0] = 1;
        let mut duplicate = fixture();
        duplicate[24] = 2;
        duplicate[25] = 1;
        let mut trailing = fixture();
        trailing.push(0);
        for invalid in [wrong_type, duplicate, fixture()[..39].to_vec(), trailing] {
            assert!(matches!(
                patch_bonus_table(&invalid, b"2: { Sora: { HpIncrease: 1 } }", &|| false),
                Err(ListPatchError::InvalidBonusTable(_))
            ));
        }
        for yaml in [
            b"2: { Sora: { RewardId: 3, HpIncrease: 1 } }".as_slice(),
            b"2: { Sora: { CharacterId: 2, HpIncrease: 1 } }".as_slice(),
            b"2: { Sora: { Description: inert } }".as_slice(),
            b"3: { Sora: { HpIncrease: 1 } }".as_slice(),
            b"256: { Sora: { HpIncrease: 1 } }".as_slice(),
            b"2: { Sora: { CharacterId: 256, HpIncrease: 1 } }".as_slice(),
            b"2:\n  Sora: { HpIncrease: 1 }\n  Sora: { HpIncrease: 2 }".as_slice(),
            b"2: { Sora: { HpIncrease: 1, Extra: 2 } }".as_slice(),
        ] {
            assert!(matches!(
                patch_bonus_table(&fixture(), yaml, &|| false),
                Err(ListPatchError::InvalidBonusPatch(_))
            ));
        }
        assert_eq!(
            patch_bonus_table(&fixture(), b"2: { Sora: { HpIncrease: 1 } }", &|| true),
            Err(ListPatchError::Cancelled)
        );
    }

    #[test]
    fn enforces_table_patch_and_description_limits() {
        assert_eq!(
            patch_bonus_table(
                &vec![0_u8; MAX_TABLE_BYTES + 1],
                b"2: { Sora: { HpIncrease: 1 } }",
                &|| false
            ),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_bonus_table(&fixture(), &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
        let description = "a".repeat(MAX_DESCRIPTION_BYTES + 1);
        let yaml = format!("2: {{ Sora: {{ HpIncrease: 1, Description: {description} }} }}");
        assert!(matches!(
            patch_bonus_table(&fixture(), yaml.as_bytes(), &|| false),
            Err(ListPatchError::InvalidBonusPatch(message))
                if message.contains("description is too large")
        ));
    }
}
