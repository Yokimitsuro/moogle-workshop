use super::{
    ListPatchError, MAX_PATCH_BYTES, MAX_PATCH_ENTRIES, MAX_TABLE_BYTES, cancelled, write_u16,
    write_u32,
};
use serde::Deserialize;
use std::collections::{BTreeMap, btree_map::Entry};

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 48;

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ByteMask {
    Number(u8),
    Text(String),
    Names(Vec<String>),
}

impl ByteMask {
    fn value(&self, kind: MaskKind) -> Result<u8, String> {
        match self {
            Self::Number(value) => kind.validate(*value),
            Self::Text(value) => parse_mask_names(value.split([',', '|']), kind),
            Self::Names(values) => parse_mask_names(values.iter().map(String::as_str), kind),
        }
    }
}

#[derive(Clone, Copy)]
enum MaskKind {
    Flags,
    AttackKind,
}

impl MaskKind {
    fn validate(self, value: u8) -> Result<u8, String> {
        let accepted = match self {
            Self::Flags => 0x3f,
            Self::AttackKind => 0x07,
        };
        if value & !accepted == 0 {
            Ok(value)
        } else {
            Err(format!("mask value {value} contains undocumented bits"))
        }
    }

    fn named(self, name: &str) -> Option<u8> {
        let normalized: String = name
            .chars()
            .filter(|character| !matches!(character, ' ' | '_' | '-'))
            .flat_map(char::to_lowercase)
            .collect();
        match (self, normalized.as_str()) {
            (_, "none") => Some(0),
            (Self::Flags, "bghit") => Some(1),
            (Self::Flags, "limitpax") => Some(2),
            (Self::Flags, "land") => Some(4),
            (Self::Flags, "capturepax") => Some(8),
            (Self::Flags, "thankyou") => Some(16),
            (Self::Flags, "killboss") => Some(32),
            (Self::AttackKind, "combofinisher") => Some(1),
            (Self::AttackKind, "aircombofinisher") => Some(2),
            (Self::AttackKind, "reactioncommand") => Some(4),
            _ => None,
        }
    }
}

fn parse_mask_names<'a>(
    names: impl Iterator<Item = &'a str>,
    kind: MaskKind,
) -> Result<u8, String> {
    let mut value = 0_u8;
    let mut found = false;
    for name in names {
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        found = true;
        let bit = if let Some(hex) = name.strip_prefix("0x") {
            u8::from_str_radix(hex, 16).map_err(|_| format!("invalid mask value {name}"))?
        } else if name.bytes().all(|byte| byte.is_ascii_digit()) {
            name.parse::<u8>()
                .map_err(|_| format!("invalid mask value {name}"))?
        } else {
            kind.named(name)
                .ok_or_else(|| format!("unknown mask name {name}"))?
        };
        value |= bit;
    }
    if !found {
        return Err("mask cannot be empty".into());
    }
    kind.validate(value)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct AttackEdit {
    id: u16,
    sub_id: u16,
    #[serde(default, rename = "Type")]
    attack_type: Option<u8>,
    #[serde(default)]
    critical_adjust: Option<u8>,
    #[serde(default)]
    power: Option<u16>,
    #[serde(default)]
    team: Option<u8>,
    #[serde(default)]
    element: Option<u8>,
    #[serde(default)]
    enemy_reaction: Option<u8>,
    #[serde(default)]
    effect_on_hit: Option<u8>,
    #[serde(default)]
    knockback_strength1: Option<i16>,
    #[serde(default)]
    knockback_strength2: Option<i16>,
    #[serde(default)]
    unknown: Option<i16>,
    #[serde(default)]
    flags: Option<ByteMask>,
    #[serde(default)]
    refact_self: Option<u8>,
    #[serde(default)]
    refact_other: Option<u8>,
    #[serde(default)]
    reflected_motion: Option<u8>,
    #[serde(default)]
    reflect_hit_back: Option<i16>,
    #[serde(default)]
    reflect_action: Option<i32>,
    #[serde(default)]
    reflect_hit_sound: Option<i32>,
    #[serde(default, rename = "ReflectRC")]
    reflect_rc: Option<u16>,
    #[serde(default)]
    reflect_range: Option<u8>,
    #[serde(default)]
    reflect_angle: Option<i8>,
    #[serde(default)]
    damage_effect: Option<u8>,
    #[serde(default)]
    switch: Option<u8>,
    #[serde(default)]
    interval: Option<u16>,
    #[serde(default)]
    floor_check: Option<u8>,
    #[serde(default)]
    drive_drain: Option<u8>,
    #[serde(default)]
    revenge_damage: Option<u8>,
    #[serde(default)]
    attack_tr_reaction: Option<u8>,
    #[serde(default)]
    combo_group: Option<u8>,
    #[serde(default)]
    random_effect: Option<u8>,
    #[serde(default)]
    kind: Option<ByteMask>,
    #[serde(default)]
    hp_drain: Option<u8>,
}

impl AttackEdit {
    fn changes_record(&self) -> bool {
        self.attack_type.is_some()
            || self.critical_adjust.is_some()
            || self.power.is_some()
            || self.team.is_some()
            || self.element.is_some()
            || self.enemy_reaction.is_some()
            || self.effect_on_hit.is_some()
            || self.knockback_strength1.is_some()
            || self.knockback_strength2.is_some()
            || self.unknown.is_some()
            || self.flags.is_some()
            || self.refact_self.is_some()
            || self.refact_other.is_some()
            || self.reflected_motion.is_some()
            || self.reflect_hit_back.is_some()
            || self.reflect_action.is_some()
            || self.reflect_hit_sound.is_some()
            || self.reflect_rc.is_some()
            || self.reflect_range.is_some()
            || self.reflect_angle.is_some()
            || self.damage_effect.is_some()
            || self.switch.is_some()
            || self.interval.is_some()
            || self.floor_check.is_some()
            || self.drive_drain.is_some()
            || self.revenge_damage.is_some()
            || self.attack_tr_reaction.is_some()
            || self.combo_group.is_some()
            || self.random_effect.is_some()
            || self.kind.is_some()
            || self.hp_drain.is_some()
    }

    fn is_complete(&self) -> bool {
        self.attack_type.is_some()
            && self.critical_adjust.is_some()
            && self.power.is_some()
            && self.team.is_some()
            && self.element.is_some()
            && self.enemy_reaction.is_some()
            && self.effect_on_hit.is_some()
            && self.knockback_strength1.is_some()
            && self.knockback_strength2.is_some()
            && self.unknown.is_some()
            && self.flags.is_some()
            && self.refact_self.is_some()
            && self.refact_other.is_some()
            && self.reflected_motion.is_some()
            && self.reflect_hit_back.is_some()
            && self.reflect_action.is_some()
            && self.reflect_hit_sound.is_some()
            && self.reflect_rc.is_some()
            && self.reflect_range.is_some()
            && self.reflect_angle.is_some()
            && self.damage_effect.is_some()
            && self.switch.is_some()
            && self.interval.is_some()
            && self.floor_check.is_some()
            && self.drive_drain.is_some()
            && self.revenge_damage.is_some()
            && self.attack_tr_reaction.is_some()
            && self.combo_group.is_some()
            && self.random_effect.is_some()
            && self.kind.is_some()
            && self.hp_drain.is_some()
    }

    fn validate(&self) -> Result<(), String> {
        if self.attack_type.is_some_and(|value| value > 6) {
            return Err(format!(
                "attack ({}, {}) has invalid Type",
                self.id, self.sub_id
            ));
        }
        if self.critical_adjust.is_some_and(|value| value > 2) {
            return Err(format!(
                "attack ({}, {}) has invalid CriticalAdjust",
                self.id, self.sub_id
            ));
        }
        if self.refact_self.is_some_and(|value| value > 2)
            || self.refact_other.is_some_and(|value| value > 2)
        {
            return Err(format!(
                "attack ({}, {}) has invalid Refact value",
                self.id, self.sub_id
            ));
        }
        if self.attack_tr_reaction.is_some_and(|value| value > 3) {
            return Err(format!(
                "attack ({}, {}) has invalid AttackTrReaction",
                self.id, self.sub_id
            ));
        }
        if let Some(flags) = &self.flags {
            flags.value(MaskKind::Flags)?;
        }
        if let Some(kind) = &self.kind {
            kind.value(MaskKind::AttackKind)?;
        }
        Ok(())
    }
}

/// Applies bounded partial edits to the documented KH2 attack-parameter table.
///
/// Existing records are selected by `(Id, SubId)`, retain their order, and
/// preserve every omitted byte. Complete new records append in deterministic
/// key order.
pub fn patch_attack_params_table(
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
        return Err(ListPatchError::InvalidAttackTable("truncated header"));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 6 {
        return Err(ListPatchError::InvalidAttackTable("unexpected file type"));
    }
    let count = u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) as usize;
    let expected = count
        .checked_mul(ENTRY_BYTES)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES))
        .ok_or(ListPatchError::InvalidAttackTable("length overflow"))?;
    if original.len() != expected {
        return Err(ListPatchError::InvalidAttackTable(
            "entry count or trailing data",
        ));
    }

    let edits: Vec<AttackEdit> = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidAttackPatch(error.to_string()))?;
    if edits.is_empty() {
        return Err(ListPatchError::InvalidAttackPatch(
            "at least one attack edit is required".into(),
        ));
    }
    if edits.len() > MAX_PATCH_ENTRIES {
        return Err(ListPatchError::InvalidAttackPatch(
            "too many attack edits".into(),
        ));
    }

    let mut offsets = BTreeMap::new();
    for index in 0..count {
        cancelled(cancel)?;
        let offset = HEADER_BYTES + index * ENTRY_BYTES;
        let sub_id = u16::from_le_bytes(original[offset..offset + 2].try_into().expect("record"));
        let id = u16::from_le_bytes(original[offset + 2..offset + 4].try_into().expect("record"));
        if offsets.insert((id, sub_id), offset).is_some() {
            return Err(ListPatchError::InvalidAttackTable("duplicate attack key"));
        }
    }

    let mut patches = BTreeMap::new();
    for edit in edits {
        cancelled(cancel)?;
        edit.validate()
            .map_err(ListPatchError::InvalidAttackPatch)?;
        let key = (edit.id, edit.sub_id);
        if !edit.changes_record() {
            return Err(ListPatchError::InvalidAttackPatch(format!(
                "attack ({}, {}) does not change any field",
                edit.id, edit.sub_id
            )));
        }
        if !offsets.contains_key(&key) && !edit.is_complete() {
            return Err(ListPatchError::InvalidAttackPatch(format!(
                "new attack ({}, {}) must declare every field",
                edit.id, edit.sub_id
            )));
        }
        if patches.insert(key, edit).is_some() {
            return Err(ListPatchError::InvalidAttackPatch(format!(
                "duplicate attack key ({}, {})",
                key.0, key.1
            )));
        }
    }

    let additions = patches
        .keys()
        .filter(|key| !offsets.contains_key(key))
        .count();
    let output_count = count
        .checked_add(additions)
        .ok_or(ListPatchError::InvalidAttackTable("count overflow"))?;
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
    for key in patches.keys() {
        if let Entry::Vacant(entry) = offsets.entry(*key) {
            write_u16(&mut output, next, key.1);
            write_u16(&mut output, next + 2, key.0);
            entry.insert(next);
            next += ENTRY_BYTES;
        }
    }

    for (key, edit) in patches {
        cancelled(cancel)?;
        let offset = offsets[&key];
        for (field_offset, value) in [
            (4, edit.attack_type),
            (5, edit.critical_adjust),
            (8, edit.team),
            (9, edit.element),
            (10, edit.enemy_reaction),
            (11, edit.effect_on_hit),
            (19, edit.refact_self),
            (20, edit.refact_other),
            (21, edit.reflected_motion),
            (34, edit.reflect_range),
            (36, edit.damage_effect),
            (37, edit.switch),
            (40, edit.floor_check),
            (41, edit.drive_drain),
            (42, edit.revenge_damage),
            (43, edit.attack_tr_reaction),
            (44, edit.combo_group),
            (45, edit.random_effect),
            (47, edit.hp_drain),
        ] {
            if let Some(value) = value {
                output[offset + field_offset] = value;
            }
        }
        if let Some(value) = edit.flags {
            output[offset + 18] = value
                .value(MaskKind::Flags)
                .map_err(ListPatchError::InvalidAttackPatch)?;
        }
        if let Some(value) = edit.kind {
            output[offset + 46] = value
                .value(MaskKind::AttackKind)
                .map_err(ListPatchError::InvalidAttackPatch)?;
        }
        if let Some(value) = edit.reflect_angle {
            output[offset + 35] = value as u8;
        }
        for (field_offset, value) in [
            (12, edit.knockback_strength1),
            (14, edit.knockback_strength2),
            (16, edit.unknown),
            (22, edit.reflect_hit_back),
        ] {
            if let Some(value) = value {
                output[offset + field_offset..offset + field_offset + 2]
                    .copy_from_slice(&value.to_le_bytes());
            }
        }
        for (field_offset, value) in [(6, edit.power), (32, edit.reflect_rc), (38, edit.interval)] {
            if let Some(value) = value {
                write_u16(&mut output, offset + field_offset, value);
            }
        }
        for (field_offset, value) in [(24, edit.reflect_action), (28, edit.reflect_hit_sound)] {
            if let Some(value) = value {
                output[offset + field_offset..offset + field_offset + 4]
                    .copy_from_slice(&value.to_le_bytes());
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
        let mut bytes = vec![0_u8; HEADER_BYTES + ENTRY_BYTES * 2];
        write_u32(&mut bytes, 0, 6);
        write_u32(&mut bytes, 4, 2);
        write_u16(&mut bytes, 8, 3);
        write_u16(&mut bytes, 10, 10);
        for (index, byte) in bytes[12..56].iter_mut().enumerate() {
            *byte = index as u8;
        }
        write_u16(&mut bytes, 56, 4);
        write_u16(&mut bytes, 58, 11);
        bytes
    }

    #[test]
    fn patches_existing_record_and_preserves_omitted_bytes() {
        let original = fixture();
        let output = patch_attack_params_table(
            &original,
            b"- { Id: 10, SubId: 3, Power: 500, ReflectAngle: -12, Flags: 'BGHit, KillBoss', Kind: [ComboFinisher, ReactionCommand] }",
            &|| false,
        )
        .unwrap();
        assert_eq!(output.len(), original.len());
        assert_eq!(u16::from_le_bytes(output[14..16].try_into().unwrap()), 500);
        assert_eq!(output[26], 33);
        assert_eq!(output[43] as i8, -12);
        assert_eq!(output[54], 5);
        for index in 0..ENTRY_BYTES {
            if !matches!(index, 6 | 7 | 18 | 35 | 46) {
                assert_eq!(output[8 + index], original[8 + index]);
            }
        }
    }

    #[test]
    fn appends_complete_records_in_key_order_and_maps_every_field() {
        const FIELDS: &str = "Type: 1, CriticalAdjust: 2, Power: 3, Team: 4, Element: 5, EnemyReaction: 6, EffectOnHit: 7, KnockbackStrength1: -8, KnockbackStrength2: -9, Unknown: -10, Flags: 3, RefactSelf: 1, RefactOther: 2, ReflectedMotion: 13, ReflectHitBack: -14, ReflectAction: -15, ReflectHitSound: -16, ReflectRC: 17, ReflectRange: 18, ReflectAngle: -19, DamageEffect: 20, Switch: 21, Interval: 22, FloorCheck: 23, DriveDrain: 24, RevengeDamage: 25, AttackTrReaction: 3, ComboGroup: 27, RandomEffect: 28, Kind: 6, HpDrain: 30";
        let yaml =
            format!("- {{ Id: 20, SubId: 2, {FIELDS} }}\n- {{ Id: 19, SubId: 9, {FIELDS} }}\n");
        let output = patch_attack_params_table(&fixture(), yaml.as_bytes(), &|| false).unwrap();
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()), 4);
        let offset = HEADER_BYTES + ENTRY_BYTES * 2;
        assert_eq!(
            u16::from_le_bytes(output[offset..offset + 2].try_into().unwrap()),
            9
        );
        assert_eq!(
            u16::from_le_bytes(output[offset + 2..offset + 4].try_into().unwrap()),
            19
        );
        assert_eq!(&output[offset + 4..offset + 12], &[1, 2, 3, 0, 4, 5, 6, 7]);
        assert_eq!(
            i16::from_le_bytes(output[offset + 12..offset + 14].try_into().unwrap()),
            -8
        );
        assert_eq!(
            i16::from_le_bytes(output[offset + 14..offset + 16].try_into().unwrap()),
            -9
        );
        assert_eq!(
            i16::from_le_bytes(output[offset + 16..offset + 18].try_into().unwrap()),
            -10
        );
        assert_eq!(&output[offset + 18..offset + 22], &[3, 1, 2, 13]);
        assert_eq!(
            i16::from_le_bytes(output[offset + 22..offset + 24].try_into().unwrap()),
            -14
        );
        assert_eq!(
            i32::from_le_bytes(output[offset + 24..offset + 28].try_into().unwrap()),
            -15
        );
        assert_eq!(
            i32::from_le_bytes(output[offset + 28..offset + 32].try_into().unwrap()),
            -16
        );
        assert_eq!(
            u16::from_le_bytes(output[offset + 32..offset + 34].try_into().unwrap()),
            17
        );
        assert_eq!(
            &output[offset + 34..offset + 38],
            &[18, (-19_i8) as u8, 20, 21]
        );
        assert_eq!(
            u16::from_le_bytes(output[offset + 38..offset + 40].try_into().unwrap()),
            22
        );
        assert_eq!(
            &output[offset + 40..offset + 48],
            &[23, 24, 25, 3, 27, 28, 6, 30]
        );
    }

    #[test]
    fn rejects_invalid_tables_patches_limits_and_cancellation() {
        let mut wrong_type = fixture();
        wrong_type[0] = 5;
        let mut duplicate = fixture();
        duplicate[56..60].copy_from_slice(&fixture()[8..12]);
        let mut trailing = fixture();
        trailing.push(0);
        for invalid in [wrong_type, duplicate, fixture()[..103].to_vec(), trailing] {
            assert!(matches!(
                patch_attack_params_table(&invalid, b"- { Id: 10, SubId: 3, Power: 4 }", &|| false),
                Err(ListPatchError::InvalidAttackTable(_))
            ));
        }
        for yaml in [
            b"[]".as_slice(),
            b"- { Id: 10, SubId: 3 }".as_slice(),
            b"- { Id: 12, SubId: 1, Power: 2 }".as_slice(),
            b"- { Id: 10, SubId: 3, Power: 2 }\n- { Id: 10, SubId: 3, Team: 2 }".as_slice(),
            b"- { Id: 10, SubId: 3, Extra: 2 }".as_slice(),
            b"- { Id: 10, SubId: 3, Type: 7 }".as_slice(),
            b"- { Id: 10, SubId: 3, CriticalAdjust: 3 }".as_slice(),
            b"- { Id: 10, SubId: 3, RefactSelf: 3 }".as_slice(),
            b"- { Id: 10, SubId: 3, AttackTrReaction: 4 }".as_slice(),
            b"- { Id: 10, SubId: 3, Flags: UnknownFlag }".as_slice(),
            b"- { Id: 10, SubId: 3, Kind: 8 }".as_slice(),
        ] {
            assert!(matches!(
                patch_attack_params_table(&fixture(), yaml, &|| false),
                Err(ListPatchError::InvalidAttackPatch(_))
            ));
        }
        assert_eq!(
            patch_attack_params_table(&fixture(), b"- { Id: 10, SubId: 3, Power: 4 }", &|| true),
            Err(ListPatchError::Cancelled)
        );
        assert_eq!(
            patch_attack_params_table(&vec![0; MAX_TABLE_BYTES + 1], b"[]", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_attack_params_table(&fixture(), &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );
    }
}
