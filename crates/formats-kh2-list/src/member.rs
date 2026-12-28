//! Which characters go with Sora in each world.

use serde::Deserialize;
use std::collections::BTreeSet;

use crate::bytes::{cancelled, put, read_u32, write_u16, write_u32};
use crate::error::ListPatchError;
use crate::limits::{MAX_PATCH_ENTRIES, MAX_TABLE_BYTES};
use crate::patch::{check_sizes, read_yaml};
use crate::worlds::world_number;

const HEADER_BYTES: usize = 8;
const VERSION: u32 = 5;
const FINAL_MIX_ENTRY_BYTES: usize = 52;
const VANILLA_ENTRY_BYTES: usize = 48;
const PARTY_RECORDS: usize = 7;
const PARTY_RECORD_BYTES: usize = 4;
const PARTY_BYTES: usize = PARTY_RECORDS * PARTY_RECORD_BYTES;
const STORY_FLAGS_PER_WORLD: u16 = 1024;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct MemberEntryPatch {
    index: usize,
    world_id: u16,
    check_story_flag: u16,
    flag_for_world: Option<String>,
    check_story_flag_negation: u16,
    #[serde(alias = "FlagNegationForWorld")]
    negation_flag_for_world: Option<String>,
    check_area: u8,
    padding: u8,
    player_size: i32,
    friend_size: i32,
    members: Vec<u16>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct PartyPatch {
    index: usize,
    player: u8,
    friend1: u8,
    friend2: u8,
    friend_world: u8,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct MemberTablePatch {
    #[serde(default)]
    memt_entries: Vec<MemberEntryPatch>,
    #[serde(default)]
    member_indices: Vec<PartyPatch>,
}

/// The number of a story flag. Each world has its own 1024 flags.
fn encoded_story_flag(value: u16, world: Option<&str>) -> Result<u16, String> {
    let Some(world) = world else {
        return Ok(value);
    };
    if value >= STORY_FLAGS_PER_WORLD {
        return Err("a named story-flag world requires a flag below 1024".into());
    }
    let number = world_number(world).ok_or_else(|| format!("unknown story-flag world {world}"))?;
    Ok(value + u16::from(number) * STORY_FLAGS_PER_WORLD)
}

impl MemberEntryPatch {
    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        let flag = encoded_story_flag(self.check_story_flag, self.flag_for_world.as_deref())?;
        let negation = encoded_story_flag(
            self.check_story_flag_negation,
            self.negation_flag_for_world.as_deref(),
        )?;
        write_u16(record, 0, self.world_id);
        write_u16(record, 2, flag);
        write_u16(record, 4, negation);
        record[6] = self.check_area;
        record[7] = self.padding;
        put(record, 8, Some(self.player_size));
        put(record, 12, Some(self.friend_size));
        for (index, member) in self.members.iter().enumerate() {
            write_u16(record, 16 + index * 2, *member);
        }
        Ok(())
    }
}

fn checked_table_length(count: usize, entry_bytes: usize) -> Option<usize> {
    count
        .checked_mul(entry_bytes)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .and_then(|bytes| bytes.checked_add(PARTY_BYTES))
}

/// The number of records and the size of each one, which depends on the version of the game.
fn read_layout(original: &[u8]) -> Result<(usize, usize), ListPatchError> {
    if original.len() < HEADER_BYTES + PARTY_BYTES {
        return Err(ListPatchError::InvalidMemberTable("truncated table"));
    }
    if read_u32(original, 0) != VERSION {
        return Err(ListPatchError::InvalidMemberTable(
            "unexpected file version",
        ));
    }
    let count = read_u32(original, 4) as usize;
    if count == 0 {
        return Err(ListPatchError::InvalidMemberTable("empty member table"));
    }
    [FINAL_MIX_ENTRY_BYTES, VANILLA_ENTRY_BYTES]
        .into_iter()
        .find(|entry| checked_table_length(count, *entry) == Some(original.len()))
        .map(|entry| (count, entry))
        .ok_or(ListPatchError::InvalidMemberTable(
            "entry count or trailing party data",
        ))
}

fn check_patch(patch: &MemberTablePatch, member_count: usize) -> Result<(), String> {
    if patch.memt_entries.is_empty() && patch.member_indices.is_empty() {
        return Err("at least one member or party-index edit is required".into());
    }
    if patch.memt_entries.len() > MAX_PATCH_ENTRIES || patch.member_indices.len() > PARTY_RECORDS {
        return Err("too many member-table edits".into());
    }
    let mut entries = BTreeSet::new();
    for MemberEntryPatch { index, members, .. } in &patch.memt_entries {
        if !entries.insert(index) {
            return Err(format!("duplicate member entry index {index}"));
        }
        if members.len() != member_count {
            return Err(format!(
                "member entry {index} requires exactly {member_count} members"
            ));
        }
    }
    let mut parties = BTreeSet::new();
    for PartyPatch { index, .. } in &patch.member_indices {
        if *index >= PARTY_RECORDS {
            return Err(format!("there is no party-index entry {index}"));
        }
        if !parties.insert(index) {
            return Err(format!("duplicate party-index entry {index}"));
        }
    }
    Ok(())
}

/// Replaces whole member records, chosen by position, and the parties at the end of the file.
/// The records between the last one and a new one are zeros.
pub fn patch_member_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    check_sizes(original, patch_yaml, cancel)?;
    let (count, entry_bytes) = read_layout(original)?;
    let patch: MemberTablePatch = read_yaml(patch_yaml, ListPatchError::InvalidMemberPatch)?;
    check_patch(&patch, (entry_bytes - 16) / 2).map_err(ListPatchError::InvalidMemberPatch)?;

    let last = patch.memt_entries.iter().map(|edit| edit.index).max();
    let new_count = last.map_or(count, |last| count.max(last.saturating_add(1)));
    if checked_table_length(new_count, entry_bytes).is_none_or(|length| length > MAX_TABLE_BYTES) {
        return Err(ListPatchError::TableTooLarge);
    }
    let (entries, parties) = original.split_at(HEADER_BYTES + count * entry_bytes);
    let mut output = entries.to_vec();
    output.resize(HEADER_BYTES + new_count * entry_bytes, 0);
    write_u32(&mut output, 4, new_count as u32);
    for edit in &patch.memt_entries {
        cancelled(cancel)?;
        let start = HEADER_BYTES + edit.index * entry_bytes;
        edit.write(&mut output[start..start + entry_bytes])
            .map_err(ListPatchError::InvalidMemberPatch)?;
    }
    let parties_start = output.len();
    output.extend(parties);
    for edit in &patch.member_indices {
        cancelled(cancel)?;
        let start = parties_start + edit.index * PARTY_RECORD_BYTES;
        output[start..start + PARTY_RECORD_BYTES].copy_from_slice(&[
            edit.player,
            edit.friend1,
            edit.friend2,
            edit.friend_world,
        ]);
    }
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const FINAL_MIX_MEMBER_COUNT: usize = 18;
    const VANILLA_MEMBER_COUNT: usize = 16;

    fn fixture(entry_bytes: usize, count: usize) -> Vec<u8> {
        let mut bytes = vec![0_u8; checked_table_length(count, entry_bytes).unwrap()];
        write_u32(&mut bytes, 0, VERSION);
        write_u32(&mut bytes, 4, count as u32);
        let party_offset = HEADER_BYTES + count * entry_bytes;
        for (index, byte) in bytes[party_offset..].iter_mut().enumerate() {
            *byte = (index + 1) as u8;
        }
        bytes
    }

    fn full_entry(index: usize, members: usize) -> String {
        let member_values = (1..=members)
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "MemtEntries:\n  - Index: {index}\n    WorldId: 2\n    CheckStoryFlag: 209\n    FlagForWorld: The World That Never Was\n    CheckStoryFlagNegation: 7\n    NegationFlagForWorld: Twilight Town\n    CheckArea: 3\n    Padding: 4\n    PlayerSize: 4299264\n    FriendSize: 1625344\n    Members: [{member_values}]\n"
        )
    }

    #[test]
    fn patches_final_mix_record_and_party_indexes() {
        let original = fixture(FINAL_MIX_ENTRY_BYTES, 1);
        let yaml = format!(
            "{}MemberIndices:\n  - Index: 2\n    Player: 15\n    Friend1: 20\n    Friend2: 32\n    FriendWorld: 42\n",
            full_entry(0, FINAL_MIX_MEMBER_COUNT)
        );
        let output = patch_member_table(&original, yaml.as_bytes(), &|| false).unwrap();
        assert_eq!(output.len(), original.len());
        assert_eq!(u16::from_le_bytes(output[8..10].try_into().unwrap()), 2);
        assert_eq!(
            u16::from_le_bytes(output[10..12].try_into().unwrap()),
            209 + 18 * STORY_FLAGS_PER_WORLD
        );
        assert_eq!(
            u16::from_le_bytes(output[12..14].try_into().unwrap()),
            7 + 2 * STORY_FLAGS_PER_WORLD
        );
        assert_eq!(output[14..16], [3, 4]);
        assert_eq!(
            i32::from_le_bytes(output[16..20].try_into().unwrap()),
            4_299_264
        );
        assert_eq!(
            i32::from_le_bytes(output[20..24].try_into().unwrap()),
            1_625_344
        );
        assert_eq!(
            &output[HEADER_BYTES + FINAL_MIX_ENTRY_BYTES + 8
                ..HEADER_BYTES + FINAL_MIX_ENTRY_BYTES + 12],
            &[15, 20, 32, 42]
        );
    }

    #[test]
    fn appends_zero_records_and_moves_the_party_trailer() {
        let original = fixture(FINAL_MIX_ENTRY_BYTES, 1);
        let output = patch_member_table(
            &original,
            full_entry(2, FINAL_MIX_MEMBER_COUNT).as_bytes(),
            &|| false,
        )
        .unwrap();
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 3);
        assert!(
            output[HEADER_BYTES + FINAL_MIX_ENTRY_BYTES..HEADER_BYTES + 2 * FINAL_MIX_ENTRY_BYTES]
                .iter()
                .all(|byte| *byte == 0)
        );
        assert_eq!(
            &output[HEADER_BYTES + 3 * FINAL_MIX_ENTRY_BYTES..],
            &original[HEADER_BYTES + FINAL_MIX_ENTRY_BYTES..]
        );
    }

    #[test]
    fn accepts_the_documented_vanilla_record_width() {
        let original = fixture(VANILLA_ENTRY_BYTES, 1);
        let output = patch_member_table(
            &original,
            full_entry(0, VANILLA_MEMBER_COUNT).as_bytes(),
            &|| false,
        )
        .unwrap();
        assert_eq!(output.len(), original.len());
        assert_eq!(
            &output[HEADER_BYTES + VANILLA_ENTRY_BYTES..],
            &original[HEADER_BYTES + VANILLA_ENTRY_BYTES..]
        );
    }

    #[test]
    fn rejects_invalid_layouts_and_patches() {
        let mut invalid_version = fixture(FINAL_MIX_ENTRY_BYTES, 1);
        write_u32(&mut invalid_version, 0, 4);
        assert!(matches!(
            patch_member_table(&invalid_version, b"MemberIndices: []", &|| false),
            Err(ListPatchError::InvalidMemberTable(_))
        ));

        let mut truncated = fixture(FINAL_MIX_ENTRY_BYTES, 1);
        truncated.pop();
        assert!(matches!(
            patch_member_table(&truncated, b"MemberIndices: []", &|| false),
            Err(ListPatchError::InvalidMemberTable(_))
        ));

        let original = fixture(FINAL_MIX_ENTRY_BYTES, 1);
        let unknown = full_entry(0, FINAL_MIX_MEMBER_COUNT)
            .replace("The World That Never Was", "Unknown World");
        assert!(matches!(
            patch_member_table(&original, unknown.as_bytes(), &|| false),
            Err(ListPatchError::InvalidMemberPatch(_))
        ));

        let wrong_members = full_entry(0, FINAL_MIX_MEMBER_COUNT - 1);
        assert!(matches!(
            patch_member_table(&original, wrong_members.as_bytes(), &|| false),
            Err(ListPatchError::InvalidMemberPatch(_))
        ));

        assert!(matches!(
            patch_member_table(
                &original,
                b"MemberIndices:\n  - Index: 7\n    Player: 1\n    Friend1: 2\n    Friend2: 3\n    FriendWorld: 4\n",
                &|| false
            ),
            Err(ListPatchError::InvalidMemberPatch(_))
        ));
    }

    #[test]
    fn accepts_the_documented_negation_world_alias() {
        let original = fixture(FINAL_MIX_ENTRY_BYTES, 1);
        let yaml = full_entry(0, FINAL_MIX_MEMBER_COUNT)
            .replace("NegationFlagForWorld", "FlagNegationForWorld");
        assert!(patch_member_table(&original, yaml.as_bytes(), &|| false).is_ok());
    }

    #[test]
    fn rejects_duplicate_indexes_empty_edits_and_excessive_growth() {
        let original = fixture(FINAL_MIX_ENTRY_BYTES, 1);
        let entry = full_entry(0, FINAL_MIX_MEMBER_COUNT);
        let duplicate_entries = format!("{entry}{}", full_entry(0, FINAL_MIX_MEMBER_COUNT));
        assert!(matches!(
            patch_member_table(&original, duplicate_entries.as_bytes(), &|| false),
            Err(ListPatchError::InvalidMemberPatch(_))
        ));
        assert!(matches!(
            patch_member_table(
                &original,
                b"MemberIndices:\n  - Index: 0\n    Player: 1\n    Friend1: 2\n    Friend2: 3\n    FriendWorld: 4\n  - Index: 0\n    Player: 5\n    Friend1: 6\n    Friend2: 7\n    FriendWorld: 8\n",
                &|| false
            ),
            Err(ListPatchError::InvalidMemberPatch(_))
        ));
        assert!(matches!(
            patch_member_table(&original, b"{}", &|| false),
            Err(ListPatchError::InvalidMemberPatch(_))
        ));
        let excessive = full_entry(200_000, FINAL_MIX_MEMBER_COUNT);
        assert_eq!(
            patch_member_table(&original, excessive.as_bytes(), &|| false),
            Err(ListPatchError::TableTooLarge)
        );
    }

    #[test]
    fn rejects_preencoded_flags_when_a_world_is_also_named() {
        let original = fixture(FINAL_MIX_ENTRY_BYTES, 1);
        let yaml = full_entry(0, FINAL_MIX_MEMBER_COUNT)
            .replace("CheckStoryFlag: 209", "CheckStoryFlag: 1024");
        assert!(matches!(
            patch_member_table(&original, yaml.as_bytes(), &|| false),
            Err(ListPatchError::InvalidMemberPatch(_))
        ));
    }

    #[test]
    fn cancellation_never_changes_the_input() {
        let original = fixture(FINAL_MIX_ENTRY_BYTES, 1);
        let before = original.clone();
        let calls = Cell::new(0);
        let result = patch_member_table(
            &original,
            full_entry(0, FINAL_MIX_MEMBER_COUNT).as_bytes(),
            &|| {
                calls.set(calls.get() + 1);
                calls.get() >= 3
            },
        );
        assert_eq!(result, Err(ListPatchError::Cancelled));
        assert_eq!(original, before);
    }
}
