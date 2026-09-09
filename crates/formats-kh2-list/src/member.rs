use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use std::collections::BTreeSet;

const HEADER_BYTES: usize = 8;
const VERSION: u32 = 5;
const FINAL_MIX_ENTRY_BYTES: usize = 52;
const VANILLA_ENTRY_BYTES: usize = 48;
const FINAL_MIX_MEMBER_COUNT: usize = 18;
const VANILLA_MEMBER_COUNT: usize = 16;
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
    #[serde(default)]
    flag_for_world: Option<String>,
    check_story_flag_negation: u16,
    #[serde(default, alias = "FlagNegationForWorld")]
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

fn world_id(name: &str) -> Option<u16> {
    let normalized = name
        .chars()
        .filter(|character| !character.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect::<String>();
    Some(match normalized.as_str() {
        "worldzz" => 0,
        "endofsea" => 1,
        "twilighttown" => 2,
        "destinyisland" => 3,
        "hollowbastion" => 4,
        "beastscastle" => 5,
        "olympuscoliseum" => 6,
        "agrabah" => 7,
        "thelandofdragons" => 8,
        "100acrewood" => 9,
        "prideland" => 10,
        "atlantica" => 11,
        "disneycastle" => 12,
        "timelessriver" => 13,
        "halloweentown" => 14,
        "worldmap" => 15,
        "portroyal" => 16,
        "spaceparanoids" => 17,
        "theworldthatneverwas" => 18,
        _ => return None,
    })
}

fn encoded_story_flag(value: u16, world: Option<&str>) -> Result<u16, ListPatchError> {
    let Some(world) = world else {
        return Ok(value);
    };
    if value >= STORY_FLAGS_PER_WORLD {
        return Err(ListPatchError::InvalidMemberPatch(
            "a named story-flag world requires a flag below 1024".into(),
        ));
    }
    let world_id = world_id(world).ok_or_else(|| {
        ListPatchError::InvalidMemberPatch(format!("unknown story-flag world {world}"))
    })?;
    value
        .checked_add(world_id * STORY_FLAGS_PER_WORLD)
        .ok_or_else(|| ListPatchError::InvalidMemberPatch("story flag overflow".into()))
}

fn write_i32(bytes: &mut [u8], offset: usize, value: i32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn checked_table_length(count: usize, entry_bytes: usize) -> Option<usize> {
    count
        .checked_mul(entry_bytes)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .and_then(|bytes| bytes.checked_add(PARTY_BYTES))
}

/// Applies complete legacy YAML records to the documented KH2 member table.
///
/// The table variant is inferred only when its length exactly matches the
/// documented 16- or 18-member layout. Existing entries keep their position;
/// higher indexes append zero-initialized records before the fixed party-index
/// trailer. The borrowed input is never modified.
pub fn patch_member_table(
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
    if original.len() < HEADER_BYTES + PARTY_BYTES {
        return Err(ListPatchError::InvalidMemberTable("truncated table"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != VERSION {
        return Err(ListPatchError::InvalidMemberTable(
            "unexpected file version",
        ));
    }
    let count = usize::try_from(u32::from_le_bytes(
        original[4..8].try_into().expect("fixed header"),
    ))
    .map_err(|_| ListPatchError::InvalidMemberTable("entry count cannot be represented"))?;
    if count == 0 {
        return Err(ListPatchError::InvalidMemberTable("empty member table"));
    }
    let (entry_bytes, member_count) =
        if checked_table_length(count, FINAL_MIX_ENTRY_BYTES) == Some(original.len()) {
            (FINAL_MIX_ENTRY_BYTES, FINAL_MIX_MEMBER_COUNT)
        } else if checked_table_length(count, VANILLA_ENTRY_BYTES) == Some(original.len()) {
            (VANILLA_ENTRY_BYTES, VANILLA_MEMBER_COUNT)
        } else {
            return Err(ListPatchError::InvalidMemberTable(
                "entry count or trailing party data",
            ));
        };

    let patch: MemberTablePatch = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidMemberPatch(error.to_string()))?;
    if patch.memt_entries.is_empty() && patch.member_indices.is_empty() {
        return Err(ListPatchError::InvalidMemberPatch(
            "at least one member or party-index edit is required".into(),
        ));
    }
    if patch.memt_entries.len() > MAX_PATCH_ENTRIES || patch.member_indices.len() > PARTY_RECORDS {
        return Err(ListPatchError::InvalidMemberPatch(
            "too many member-table edits".into(),
        ));
    }

    let mut entry_indexes = BTreeSet::new();
    for edit in &patch.memt_entries {
        cancelled(cancel)?;
        if !entry_indexes.insert(edit.index) {
            return Err(ListPatchError::InvalidMemberPatch(format!(
                "duplicate member entry index {}",
                edit.index
            )));
        }
        if edit.members.len() != member_count {
            return Err(ListPatchError::InvalidMemberPatch(format!(
                "member entry {} requires exactly {member_count} members",
                edit.index
            )));
        }
        encoded_story_flag(edit.check_story_flag, edit.flag_for_world.as_deref())?;
        encoded_story_flag(
            edit.check_story_flag_negation,
            edit.negation_flag_for_world.as_deref(),
        )?;
    }
    let mut party_indexes = BTreeSet::new();
    for edit in &patch.member_indices {
        if edit.index >= PARTY_RECORDS {
            return Err(ListPatchError::InvalidMemberPatch(format!(
                "party-index entry {} is outside the fixed seven-record table",
                edit.index
            )));
        }
        if !party_indexes.insert(edit.index) {
            return Err(ListPatchError::InvalidMemberPatch(format!(
                "duplicate party-index entry {}",
                edit.index
            )));
        }
    }

    let output_count = patch
        .memt_entries
        .iter()
        .map(|edit| edit.index.saturating_add(1))
        .max()
        .unwrap_or(count)
        .max(count);
    if output_count > u32::MAX as usize {
        return Err(ListPatchError::TableTooLarge);
    }
    let output_len =
        checked_table_length(output_count, entry_bytes).ok_or(ListPatchError::TableTooLarge)?;
    if output_len > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }

    let original_party_offset = HEADER_BYTES + count * entry_bytes;
    let output_party_offset = HEADER_BYTES + output_count * entry_bytes;
    let mut output = vec![0_u8; output_len];
    output[..original_party_offset].copy_from_slice(&original[..original_party_offset]);
    output[output_party_offset..]
        .copy_from_slice(&original[original_party_offset..original_party_offset + PARTY_BYTES]);
    write_u32(&mut output, 4, output_count as u32);

    for edit in patch.memt_entries {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + edit.index * entry_bytes;
        write_u16(&mut output, offset, edit.world_id);
        write_u16(
            &mut output,
            offset + 2,
            encoded_story_flag(edit.check_story_flag, edit.flag_for_world.as_deref())?,
        );
        write_u16(
            &mut output,
            offset + 4,
            encoded_story_flag(
                edit.check_story_flag_negation,
                edit.negation_flag_for_world.as_deref(),
            )?,
        );
        output[offset + 6] = edit.check_area;
        output[offset + 7] = edit.padding;
        write_i32(&mut output, offset + 8, edit.player_size);
        write_i32(&mut output, offset + 12, edit.friend_size);
        for (index, member) in edit.members.into_iter().enumerate() {
            write_u16(&mut output, offset + 16 + index * 2, member);
        }
    }
    for edit in patch.member_indices {
        cancelled(cancel)?;
        let offset = output_party_offset + edit.index * PARTY_RECORD_BYTES;
        output[offset..offset + PARTY_RECORD_BYTES].copy_from_slice(&[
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
