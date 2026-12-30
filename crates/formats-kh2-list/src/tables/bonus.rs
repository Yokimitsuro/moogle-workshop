//! What the characters get after an event or a boss.

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;
use std::fmt;

use crate::error::ListPatchError;
use crate::patch::{check_sizes, read_yaml};
use crate::records::{RecordEdit, apply_edits, fields};

const ENTRY_BYTES: usize = 16;

const MAX_DESCRIPTION_BYTES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
enum Character {
    Sora,
    Donald,
    Goofy,
    Mickey,
    Auron,
    #[serde(alias = "Ping/Mulan", alias = "PingMulan")]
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
    reward_id: Option<u8>,
    character_id: Option<u8>,
    hp_increase: Option<u8>,
    mp_increase: Option<u8>,
    drive_gauge_upgrade: Option<u8>,
    item_slot_upgrade: Option<u8>,
    accessory_slot_upgrade: Option<u8>,
    armor_slot_upgrade: Option<u8>,
    bonus_item1: Option<u16>,
    bonus_item2: Option<u16>,
    #[serde(alias = "Padding")]
    unknown0c: Option<i32>,
    description: Option<String>,
}

fields!(BonusEdit {
    hp_increase: 2,
    mp_increase: 3,
    drive_gauge_upgrade: 4,
    item_slot_upgrade: 5,
    accessory_slot_upgrade: 6,
    armor_slot_upgrade: 7,
    bonus_item1: 8,
    bonus_item2: 10,
    unknown0c: 12,
});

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

/// The reward of one character.
struct CharacterBonus {
    reward: u8,
    character: Character,
    edit: BonusEdit,
}

impl RecordEdit for CharacterBonus {
    type Key = (u8, u8);

    const NAME: &'static str = "bonus";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const FILE_TYPE: u32 = 2;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidBonusTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidBonusPatch;

    fn key(&self) -> Self::Key {
        (self.reward, self.character.id())
    }

    fn read_key(record: &[u8]) -> Self::Key {
        (record[0], record[1])
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        (record[0], record[1]) = key;
    }

    fn check(&self) -> Result<(), String> {
        let (reward, character) = self.key();
        if self.edit.reward_id.is_some_and(|id| id != reward) {
            return Err("RewardId is not the one of its group".into());
        }
        if self.edit.character_id.is_some_and(|id| id != character) {
            return Err(format!(
                "CharacterId is not the one of {:?}",
                self.character
            ));
        }
        let description = self.edit.description.as_deref().unwrap_or_default();
        if description.len() > MAX_DESCRIPTION_BYTES {
            return Err("its description is too large".into());
        }
        Ok(())
    }

    fn changes_record(&self) -> bool {
        self.edit.declares_any()
    }

    fn is_complete(&self) -> bool {
        self.edit.declares_all()
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        self.edit.write_fields(record);
        Ok(())
    }
}

/// Changes the rewards. The patch has the characters of each reward. `Description` is only
/// for people and is not stored.
pub fn patch_bonus_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    check_sizes(original, patch_yaml, cancel)?;
    let patch: BonusPatch = read_yaml(patch_yaml, ListPatchError::InvalidBonusPatch)?;
    let mut edits = Vec::new();
    for (reward, characters) in patch.0 {
        for (character, edit) in characters.0 {
            edits.push(CharacterBonus {
                reward,
                character,
                edit,
            });
        }
    }
    apply_edits(original, edits, cancel)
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
            b"2:\n  Sora: { HpIncrease: 31 }\n  Donald: { MpIncrease: 32 }\n  Ping/Mulan: { CharacterId: 6, HpIncrease: 1, MpIncrease: 2, DriveGaugeUpgrade: 3, ItemSlotUpgrade: 4, AccessorySlotUpgrade: 5, ArmorSlotUpgrade: 6, BonusItem1: 7, BonusItem2: 8, Padding: 0 }\n",
            &|| false,
        )
        .unwrap();
        assert_eq!(&output[40..42], &[2, 6]);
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
