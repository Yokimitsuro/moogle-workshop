use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const VERSION: u32 = 1;
const WORLD_COUNT: usize = 19;
const HEADER_BYTES: usize = 8 + WORLD_COUNT * 4;
const ENTRY_BYTES: usize = 64;
const BGM_COUNT: usize = 8;
const RESERVED_BYTES: usize = 11;
const KNOWN_FLAGS: u32 = 0x1f;

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum FlagsPatch {
    Number(u32),
    Names(String),
    NameList(Vec<String>),
}

impl FlagsPatch {
    fn value(&self) -> Result<u32, ListPatchError> {
        match self {
            Self::Number(value) => {
                if value & !KNOWN_FLAGS != 0 {
                    return Err(ListPatchError::InvalidAreaInfoPatch(format!(
                        "flags contain unknown bits 0x{:x}",
                        value & !KNOWN_FLAGS
                    )));
                }
                Ok(*value)
            }
            Self::Names(names) => parse_flag_names(names.split(',')),
            Self::NameList(names) => parse_flag_names(names.iter().map(String::as_str)),
        }
    }
}

fn parse_flag_names<'a>(names: impl Iterator<Item = &'a str>) -> Result<u32, ListPatchError> {
    let mut value = 0_u32;
    let mut found = false;
    for name in names {
        let normalized = name.trim().to_ascii_lowercase();
        if normalized.is_empty() {
            continue;
        }
        found = true;
        value |= match normalized.as_str() {
            "isknownarea" => 0x01,
            "indoorarea" => 0x02,
            "monochrome" => 0x04,
            "noshadow" => 0x08,
            "hasglow" => 0x10,
            _ => {
                return Err(ListPatchError::InvalidAreaInfoPatch(format!(
                    "unknown area-info flag '{name}'"
                )));
            }
        };
    }
    if !found {
        return Err(ListPatchError::InvalidAreaInfoPatch(
            "flags must contain a documented name or numeric value".into(),
        ));
    }
    Ok(value)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct BgmPatch {
    #[serde(default)]
    bgm_field: Option<u16>,
    #[serde(default)]
    bgm_battle: Option<u16>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct AreaPatch {
    #[serde(default)]
    flags: Option<FlagsPatch>,
    #[serde(default)]
    reverb: Option<i32>,
    #[serde(default)]
    sound_effect_bank1: Option<i32>,
    #[serde(default)]
    sound_effect_bank2: Option<i32>,
    #[serde(default)]
    bgms: Option<Vec<BgmPatch>>,
    #[serde(default)]
    voice: Option<u16>,
    #[serde(default)]
    navigation_map_item: Option<u16>,
    #[serde(default)]
    command: Option<u8>,
    #[serde(default)]
    reserved: Option<Vec<u8>>,
}

impl AreaPatch {
    fn is_empty(&self) -> bool {
        self.flags.is_none()
            && self.reverb.is_none()
            && self.sound_effect_bank1.is_none()
            && self.sound_effect_bank2.is_none()
            && self.bgms.is_none()
            && self.voice.is_none()
            && self.navigation_map_item.is_none()
            && self.command.is_none()
            && self.reserved.is_none()
    }

    fn validate(&self) -> Result<(), ListPatchError> {
        if self.is_empty() {
            return Err(ListPatchError::InvalidAreaInfoPatch(
                "an area edit must contain at least one field".into(),
            ));
        }
        if let Some(flags) = &self.flags {
            flags.value()?;
        }
        if let Some(bgms) = &self.bgms
            && (bgms.is_empty() || bgms.len() > BGM_COUNT)
        {
            return Err(ListPatchError::InvalidAreaInfoPatch(
                "Bgms must contain between one and eight entries".into(),
            ));
        }
        if let Some(reserved) = &self.reserved
            && !reserved.is_empty()
            && reserved.len() != RESERVED_BYTES
        {
            return Err(ListPatchError::InvalidAreaInfoPatch(
                "Reserved must be empty or contain exactly eleven bytes".into(),
            ));
        }
        Ok(())
    }
}

struct AreaEdits(BTreeMap<usize, AreaPatch>);

impl<'de> Deserialize<'de> for AreaEdits {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct AreaEditsVisitor;

        impl<'de> Visitor<'de> for AreaEditsVisitor {
            type Value = AreaEdits;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping from area indexes to partial area-info records")
            }

            fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut edits = BTreeMap::new();
                while let Some((index, edit)) = map.next_entry::<usize, AreaPatch>()? {
                    if edits.len() >= MAX_PATCH_ENTRIES {
                        return Err(serde::de::Error::custom("too many area-info edits"));
                    }
                    if edits.insert(index, edit).is_some() {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate area index {index}"
                        )));
                    }
                }
                Ok(AreaEdits(edits))
            }
        }

        deserializer.deserialize_map(AreaEditsVisitor)
    }
}

struct AreaInfoPatch(Vec<(String, AreaEdits)>);

impl<'de> Deserialize<'de> for AreaInfoPatch {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct AreaInfoPatchVisitor;

        impl<'de> Visitor<'de> for AreaInfoPatchVisitor {
            type Value = AreaInfoPatch;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping from world names to area edits")
            }

            fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut worlds = Vec::new();
                while let Some(entry) = map.next_entry::<String, AreaEdits>()? {
                    if worlds.len() >= WORLD_COUNT {
                        return Err(serde::de::Error::custom("too many world mappings"));
                    }
                    worlds.push(entry);
                }
                Ok(AreaInfoPatch(worlds))
            }
        }

        deserializer.deserialize_map(AreaInfoPatchVisitor)
    }
}

fn world_index(name: &str) -> Option<usize> {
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

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("bounded slice"))
}

fn write_i32(bytes: &mut [u8], offset: usize, value: i32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn parse_table(
    original: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<Vec<[u8; ENTRY_BYTES]>>, ListPatchError> {
    if original.len() < HEADER_BYTES {
        return Err(ListPatchError::InvalidAreaInfoTable("truncated header"));
    }
    if read_u32(original, 0) != VERSION {
        return Err(ListPatchError::InvalidAreaInfoTable("unexpected version"));
    }
    if read_u32(original, 4) as usize != WORLD_COUNT {
        return Err(ListPatchError::InvalidAreaInfoTable(
            "unexpected world count",
        ));
    }

    let mut worlds = Vec::with_capacity(WORLD_COUNT);
    let mut expected_offset = HEADER_BYTES;
    for world in 0..WORLD_COUNT {
        cancelled(cancel)?;
        let pointer = 8 + world * 4;
        let count = read_u16(original, pointer) as usize;
        let offset = read_u16(original, pointer + 2) as usize;
        if offset != expected_offset {
            return Err(ListPatchError::InvalidAreaInfoTable(
                "non-canonical or overlapping world block",
            ));
        }
        let end = count
            .checked_mul(ENTRY_BYTES)
            .and_then(|size| offset.checked_add(size))
            .ok_or(ListPatchError::InvalidAreaInfoTable("length overflow"))?;
        if end > original.len() {
            return Err(ListPatchError::InvalidAreaInfoTable(
                "truncated world block",
            ));
        }
        let mut entries = Vec::with_capacity(count);
        let (records, remainder) = original[offset..end].as_chunks::<ENTRY_BYTES>();
        debug_assert!(remainder.is_empty());
        for record in records {
            cancelled(cancel)?;
            entries.push(*record);
        }
        worlds.push(entries);
        expected_offset = end;
    }
    if expected_offset != original.len() {
        return Err(ListPatchError::InvalidAreaInfoTable("trailing data"));
    }
    Ok(worlds)
}

fn apply_patch(record: &mut [u8; ENTRY_BYTES], patch: AreaPatch) -> Result<(), ListPatchError> {
    if let Some(flags) = patch.flags {
        let value = flags.value()?;
        if value != 0 {
            write_u32(record, 0, value);
        }
    }
    if let Some(value) = patch.reverb
        && value != 0
    {
        write_i32(record, 4, value);
    }
    if let Some(value) = patch.sound_effect_bank1
        && value != 0
    {
        write_i32(record, 8, value);
    }
    if let Some(value) = patch.sound_effect_bank2
        && value != 0
    {
        write_i32(record, 12, value);
    }
    if let Some(bgms) = patch.bgms {
        for (index, bgm) in bgms.into_iter().enumerate() {
            if let Some(value) = bgm.bgm_field
                && value != 0
            {
                write_u16(record, 16 + index * 4, value);
            }
            if let Some(value) = bgm.bgm_battle
                && value != 0
            {
                write_u16(record, 18 + index * 4, value);
            }
        }
    }
    if let Some(value) = patch.voice
        && value != 0
    {
        write_u16(record, 48, value);
    }
    if let Some(value) = patch.navigation_map_item
        && value != 0
    {
        write_u16(record, 50, value);
    }
    if let Some(value) = patch.command
        && value != 0
    {
        record[52] = value;
    }
    if let Some(reserved) = patch.reserved {
        record[53..64].fill(0);
        if !reserved.is_empty() {
            record[53..64].copy_from_slice(&reserved);
        }
    }
    Ok(())
}

fn serialize_table(
    worlds: &[Vec<[u8; ENTRY_BYTES]>],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    let total_entries = worlds.iter().try_fold(0_usize, |total, world| {
        total
            .checked_add(world.len())
            .ok_or(ListPatchError::InvalidAreaInfoTable("entry count overflow"))
    })?;
    let length = total_entries
        .checked_mul(ENTRY_BYTES)
        .and_then(|size| HEADER_BYTES.checked_add(size))
        .ok_or(ListPatchError::InvalidAreaInfoTable("length overflow"))?;
    if length > MAX_TABLE_BYTES {
        return Err(ListPatchError::TableTooLarge);
    }

    let mut output = vec![0_u8; length];
    write_u32(&mut output, 0, VERSION);
    write_u32(&mut output, 4, WORLD_COUNT as u32);
    let mut offset = HEADER_BYTES;
    for (world_index, world) in worlds.iter().enumerate() {
        cancelled(cancel)?;
        let count = u16::try_from(world.len()).map_err(|_| {
            ListPatchError::InvalidAreaInfoPatch("a world contains more than 65535 areas".into())
        })?;
        let encoded_offset = u16::try_from(offset).map_err(|_| {
            ListPatchError::InvalidAreaInfoPatch("a world block offset exceeds 65535 bytes".into())
        })?;
        let pointer = 8 + world_index * 4;
        write_u16(&mut output, pointer, count);
        write_u16(&mut output, pointer + 2, encoded_offset);
        for entry in world {
            cancelled(cancel)?;
            output[offset..offset + ENTRY_BYTES].copy_from_slice(entry);
            offset += ENTRY_BYTES;
        }
    }
    Ok(output)
}

/// Applies a bounded, partial YAML patch to a validated KH2 `arif` table.
///
/// The original input is borrowed and never modified. World blocks are rebuilt
/// only in memory, with canonical absolute pointers, before the result is
/// returned.
pub fn patch_area_info_table(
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
    let mut worlds = parse_table(original, cancel)?;
    let patch: AreaInfoPatch = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidAreaInfoPatch(error.to_string()))?;
    if patch.0.is_empty() {
        return Err(ListPatchError::InvalidAreaInfoPatch(
            "at least one world edit is required".into(),
        ));
    }

    let mut selected_worlds = BTreeSet::new();
    let mut edit_count = 0_usize;
    for (world_name, edits) in &patch.0 {
        let world = world_index(world_name).ok_or_else(|| {
            ListPatchError::InvalidAreaInfoPatch(format!("unknown world '{world_name}'"))
        })?;
        if !selected_worlds.insert(world) {
            return Err(ListPatchError::InvalidAreaInfoPatch(format!(
                "world '{world_name}' is selected more than once"
            )));
        }
        if edits.0.is_empty() {
            return Err(ListPatchError::InvalidAreaInfoPatch(format!(
                "world '{world_name}' has no area edits"
            )));
        }
        edit_count = edit_count.checked_add(edits.0.len()).ok_or_else(|| {
            ListPatchError::InvalidAreaInfoPatch("area edit count overflow".into())
        })?;
        if edit_count > MAX_PATCH_ENTRIES {
            return Err(ListPatchError::InvalidAreaInfoPatch(
                "too many area-info edits".into(),
            ));
        }
        for edit in edits.0.values() {
            edit.validate()?;
        }
    }

    for (world_name, edits) in patch.0 {
        cancelled(cancel)?;
        let world = world_index(&world_name).expect("validated world name");
        for (area, edit) in edits.0 {
            cancelled(cancel)?;
            let wanted = area.checked_add(1).ok_or_else(|| {
                ListPatchError::InvalidAreaInfoPatch("area index overflow".into())
            })?;
            if wanted > MAX_PATCH_ENTRIES {
                return Err(ListPatchError::InvalidAreaInfoPatch(
                    "area expansion exceeds the bounded entry limit".into(),
                ));
            }
            let world_entries = &mut worlds[world];
            world_entries.resize(wanted.max(world_entries.len()), [0_u8; ENTRY_BYTES]);
            apply_patch(&mut world_entries[area], edit)?;
        }
    }
    cancelled(cancel)?;
    serialize_table(&worlds, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn fixture(counts: &[usize; WORLD_COUNT]) -> Vec<u8> {
        let worlds = counts
            .iter()
            .enumerate()
            .map(|(world, count)| {
                (0..*count)
                    .map(|area| {
                        let mut entry = [0_u8; ENTRY_BYTES];
                        write_u32(&mut entry, 0, 1);
                        write_i32(&mut entry, 4, world as i32 + 10);
                        write_i32(&mut entry, 8, area as i32 + 20);
                        entry
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        serialize_table(&worlds, &|| false).unwrap()
    }

    #[test]
    fn patches_documented_fields_and_preserves_unspecified_values() {
        let mut counts = [0_usize; WORLD_COUNT];
        counts[1] = 3;
        let original = fixture(&counts);
        let patch = b"End of Sea:\n  2:\n    Flags: IsKnownArea, IndoorArea, Monochrome\n    Reverb: 10\n    SoundEffectBank1: 20\n    SoundEffectBank2: 30\n    Bgms:\n      - BgmField: 2000\n        BgmBattle: 2001\n      - BgmField: 600\n        BgmBattle: 601\n    Voice: 40\n    NavigationMapItem: 50\n    Command: 60\n    Reserved: []\n";
        let output = patch_area_info_table(&original, patch, &|| false).unwrap();
        let offset = read_u16(&output, 8 + 4 + 2) as usize + 2 * ENTRY_BYTES;
        assert_eq!(read_u32(&output, offset), 0x07);
        assert_eq!(
            i32::from_le_bytes(output[offset + 4..offset + 8].try_into().unwrap()),
            10
        );
        assert_eq!(
            i32::from_le_bytes(output[offset + 8..offset + 12].try_into().unwrap()),
            20
        );
        assert_eq!(read_u16(&output, offset + 16), 2000);
        assert_eq!(read_u16(&output, offset + 18), 2001);
        assert_eq!(read_u16(&output, offset + 20), 600);
        assert_eq!(read_u16(&output, offset + 48), 40);
        assert_eq!(read_u16(&output, offset + 50), 50);
        assert_eq!(output[offset + 52], 60);
        assert!(
            output[offset + 53..offset + 64]
                .iter()
                .all(|byte| *byte == 0)
        );
        assert_eq!(output.len(), original.len());
    }

    #[test]
    fn appends_zero_entries_and_relocates_later_worlds() {
        let mut counts = [0_usize; WORLD_COUNT];
        counts[1] = 1;
        counts[2] = 1;
        let original = fixture(&counts);
        let old_world_two = read_u16(&original, 8 + 2 * 4 + 2);
        let output =
            patch_area_info_table(&original, b"EndOfSea:\n  2:\n    Voice: 44\n", &|| false)
                .unwrap();
        assert_eq!(read_u16(&output, 8 + 4), 3);
        assert_eq!(
            read_u16(&output, 8 + 2 * 4 + 2),
            old_world_two + 2 * ENTRY_BYTES as u16
        );
        let world_one = read_u16(&output, 8 + 4 + 2) as usize;
        assert!(
            output[world_one + ENTRY_BYTES..world_one + 2 * ENTRY_BYTES]
                .iter()
                .all(|byte| *byte == 0)
        );
        assert_eq!(read_u16(&output, world_one + 2 * ENTRY_BYTES + 48), 44);
    }

    #[test]
    fn accepts_numeric_and_sequence_flags() {
        let mut counts = [0_usize; WORLD_COUNT];
        counts[0] = 2;
        let original = fixture(&counts);
        let output = patch_area_info_table(
            &original,
            b"World ZZ:\n  0:\n    Flags: 17\n  1:\n    Flags: [IndoorArea, NoShadow]\n",
            &|| false,
        )
        .unwrap();
        let base = read_u16(&output, 10) as usize;
        assert_eq!(read_u32(&output, base), 17);
        assert_eq!(read_u32(&output, base + ENTRY_BYTES), 10);
    }

    #[test]
    fn rejects_malformed_tables_before_patching() {
        let counts = [0_usize; WORLD_COUNT];
        let original = fixture(&counts);
        let mut wrong_version = original.clone();
        write_u32(&mut wrong_version, 0, 2);
        assert!(matches!(
            patch_area_info_table(&wrong_version, b"WorldZZ:\n  0:\n    Voice: 1\n", &|| false),
            Err(ListPatchError::InvalidAreaInfoTable(_))
        ));
        let mut wrong_count = original.clone();
        write_u32(&mut wrong_count, 4, 18);
        assert!(matches!(
            patch_area_info_table(&wrong_count, b"WorldZZ:\n  0:\n    Voice: 1\n", &|| false),
            Err(ListPatchError::InvalidAreaInfoTable(_))
        ));
        let mut bad_pointer = original.clone();
        write_u16(&mut bad_pointer, 10, (HEADER_BYTES + 1) as u16);
        assert!(matches!(
            patch_area_info_table(&bad_pointer, b"WorldZZ:\n  0:\n    Voice: 1\n", &|| false),
            Err(ListPatchError::InvalidAreaInfoTable(_))
        ));
        let mut trailing = original.clone();
        trailing.push(0);
        assert!(matches!(
            patch_area_info_table(&trailing, b"WorldZZ:\n  0:\n    Voice: 1\n", &|| false),
            Err(ListPatchError::InvalidAreaInfoTable(_))
        ));
    }

    #[test]
    fn rejects_ambiguous_or_unsupported_patches() {
        let mut counts = [0_usize; WORLD_COUNT];
        counts[1] = 1;
        let original = fixture(&counts);
        for patch in [
            "Unknown:\n  0:\n    Voice: 1\n",
            "End of Sea:\n  0:\n    Flags: UnknownFlag\n",
            "End of Sea:\n  0:\n    Flags: 32\n",
            "End of Sea:\n  0:\n    Bgms: []\n",
            "End of Sea:\n  0:\n    Reserved: [1]\n",
            "End of Sea:\n  0: {}\n",
            "End of Sea: {}\n",
            "{}\n",
        ] {
            assert!(
                matches!(
                    patch_area_info_table(&original, patch.as_bytes(), &|| false),
                    Err(ListPatchError::InvalidAreaInfoPatch(_))
                ),
                "patch should fail: {patch}"
            );
        }
        assert!(matches!(
            patch_area_info_table(
                &original,
                b"End of Sea:\n  0:\n    Voice: 1\nEndOfSea:\n  0:\n    Voice: 2\n",
                &|| false
            ),
            Err(ListPatchError::InvalidAreaInfoPatch(_))
        ));
    }

    #[test]
    fn rejects_excessive_growth_and_cancellation_preserves_input() {
        let mut counts = [0_usize; WORLD_COUNT];
        counts[1] = 1;
        let original = fixture(&counts);
        assert!(matches!(
            patch_area_info_table(&original, b"End of Sea:\n  4096:\n    Voice: 1\n", &|| {
                false
            }),
            Err(ListPatchError::InvalidAreaInfoPatch(_))
        ));
        let before = original.clone();
        let calls = Cell::new(0);
        let result =
            patch_area_info_table(&original, b"End of Sea:\n  0:\n    Voice: 1\n", &|| {
                calls.set(calls.get() + 1);
                calls.get() >= 4
            });
        assert_eq!(result, Err(ListPatchError::Cancelled));
        assert_eq!(original, before);
    }
}
