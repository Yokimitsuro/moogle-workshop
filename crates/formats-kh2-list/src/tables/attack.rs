//! Damage and effects of the attacks.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};

use crate::bytes::{put, read_u16, write_u16};
use crate::error::ListPatchError;
use crate::records::{RecordEdit, fields, patch_records};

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

/// A number, or the name that it has in the documentation of the table.
#[derive(Deserialize)]
#[serde(untagged)]
enum Choice {
    Number(u8),
    Name(String),
}

fn choice<'de, D: Deserializer<'de>>(
    deserializer: D,
    names: &[&str],
) -> Result<Option<u8>, D::Error> {
    let name = match Option::<Choice>::deserialize(deserializer)? {
        None => return Ok(None),
        Some(Choice::Number(value)) => return Ok(Some(value)),
        Some(Choice::Name(name)) => name,
    };
    names
        .iter()
        .position(|known| known.eq_ignore_ascii_case(&name))
        .map(|value| Some(value as u8))
        .ok_or_else(|| D::Error::custom(format!("unknown value {name}")))
}

fn attack_type<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u8>, D::Error> {
    const NAMES: &[&str] = &[
        "NormalAttack",
        "PierceArmor",
        "Guard",
        "SGuard",
        "Special",
        "Cure",
        "CCure",
    ];
    choice(deserializer, NAMES)
}

fn refact<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u8>, D::Error> {
    choice(deserializer, &["Reflect", "Guard", "Nothing"])
}

fn tr_reaction<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u8>, D::Error> {
    choice(deserializer, &["Attack", "Charge", "Crash", "Wall"])
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct AttackEdit {
    id: u16,
    sub_id: u16,
    #[serde(rename = "Type", default, deserialize_with = "attack_type")]
    attack_type: Option<u8>,
    critical_adjust: Option<u8>,
    power: Option<u16>,
    team: Option<u8>,
    element: Option<u8>,
    enemy_reaction: Option<u8>,
    effect_on_hit: Option<u8>,
    knockback_strength1: Option<i16>,
    knockback_strength2: Option<i16>,
    unknown: Option<i16>,
    flags: Option<ByteMask>,
    #[serde(default, deserialize_with = "refact")]
    refact_self: Option<u8>,
    #[serde(default, deserialize_with = "refact")]
    refact_other: Option<u8>,
    reflected_motion: Option<u8>,
    #[serde(alias = "ReflectedHitBack")]
    reflect_hit_back: Option<i16>,
    reflect_action: Option<i32>,
    reflect_hit_sound: Option<i32>,
    #[serde(rename = "ReflectRC")]
    reflect_rc: Option<u16>,
    reflect_range: Option<u8>,
    reflect_angle: Option<i8>,
    damage_effect: Option<u8>,
    switch: Option<u8>,
    interval: Option<u16>,
    floor_check: Option<u8>,
    drive_drain: Option<u8>,
    revenge_damage: Option<u8>,
    #[serde(default, deserialize_with = "tr_reaction")]
    attack_tr_reaction: Option<u8>,
    combo_group: Option<u8>,
    random_effect: Option<u8>,
    kind: Option<ByteMask>,
    #[serde(alias = "HPDrain")]
    hp_drain: Option<u8>,
}

fields!(AttackEdit {
    attack_type: 4,
    critical_adjust: 5,
    power: 6,
    team: 8,
    element: 9,
    enemy_reaction: 10,
    effect_on_hit: 11,
    knockback_strength1: 12,
    knockback_strength2: 14,
    unknown: 16,
    refact_self: 19,
    refact_other: 20,
    reflected_motion: 21,
    reflect_hit_back: 22,
    reflect_action: 24,
    reflect_hit_sound: 28,
    reflect_rc: 32,
    reflect_range: 34,
    reflect_angle: 35,
    damage_effect: 36,
    switch: 37,
    interval: 38,
    floor_check: 40,
    drive_drain: 41,
    revenge_damage: 42,
    attack_tr_reaction: 43,
    combo_group: 44,
    random_effect: 45,
    hp_drain: 47,
});

impl AttackEdit {
    /// The two fields that can be written with names, and their positions.
    fn masks(&self) -> Result<[(usize, Option<u8>); 2], String> {
        let value =
            |mask: &Option<ByteMask>, kind| mask.as_ref().map(|mask| mask.value(kind)).transpose();
        Ok([
            (18, value(&self.flags, MaskKind::Flags)?),
            (46, value(&self.kind, MaskKind::AttackKind)?),
        ])
    }
}

impl RecordEdit for AttackEdit {
    type Key = (u16, u16);

    const NAME: &'static str = "attack";
    const RECORD_BYTES: usize = ENTRY_BYTES;
    const FILE_TYPE: u32 = 6;
    const REPEATS_KEYS: bool = true;
    const HAS_EXTRA_DATA: bool = true;
    const BAD_TABLE: fn(&'static str) -> ListPatchError = ListPatchError::InvalidAttackTable;
    const BAD_PATCH: fn(String) -> ListPatchError = ListPatchError::InvalidAttackPatch;

    fn key(&self) -> Self::Key {
        (self.id, self.sub_id)
    }

    fn read_key(record: &[u8]) -> Self::Key {
        (read_u16(record, 2), read_u16(record, 0))
    }

    fn write_key(key: Self::Key, record: &mut [u8]) {
        write_u16(record, 0, key.1);
        write_u16(record, 2, key.0);
    }

    fn variant(&self) -> Option<u8> {
        self.switch
    }

    fn read_variant(record: &[u8]) -> Option<u8> {
        record.get(37).copied()
    }

    fn check(&self) -> Result<(), String> {
        for (name, value, maximum) in [
            ("Type", self.attack_type, 6),
            ("CriticalAdjust", self.critical_adjust, 2),
            ("RefactSelf", self.refact_self, 2),
            ("RefactOther", self.refact_other, 2),
            ("AttackTrReaction", self.attack_tr_reaction, 3),
        ] {
            if value.is_some_and(|value| value > maximum) {
                return Err(format!("{name} cannot be more than {maximum}"));
            }
        }
        self.masks().map(drop)
    }

    fn changes_record(&self) -> bool {
        self.declares_any() || self.flags.is_some() || self.kind.is_some()
    }

    fn is_complete(&self) -> bool {
        self.declares_all() && self.flags.is_some() && self.kind.is_some()
    }

    fn write(&self, record: &mut [u8]) -> Result<(), String> {
        self.write_fields(record);
        for (offset, value) in self.masks()? {
            put(record, offset, value);
        }
        Ok(())
    }
}

/// Changes the attacks. Records are chosen by `Id` and `SubId`.
pub fn patch_attack_params_table(
    original: &[u8],
    patch_yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, ListPatchError> {
    patch_records::<AttackEdit>(original, patch_yaml, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::write_u32;
    use crate::limits::{MAX_PATCH_BYTES, MAX_TABLE_BYTES};
    use crate::records::HEADER_BYTES;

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
    fn repeated_attacks_and_the_text_after_them_are_kept() {
        let mut original = fixture();
        original.copy_within(8..12, 56);
        original[8 + 37] = 1;
        original[56 + 37] = 2;
        original.extend(b"idle\0");
        let patch =
            |yaml: &str| patch_attack_params_table(&original, yaml.as_bytes(), &|| false).unwrap();
        let output = patch(
            "[{ Id: 10, SubId: 3, Switch: 2, Power: 5 }, { Id: 10, SubId: 3, Switch: 2, Power: 6 }]",
        );
        assert_eq!(output.len(), original.len());
        assert!(output.ends_with(b"idle\0"));
        assert_eq!(output[8..56], original[8..56]);
        assert_eq!(output[56 + 6], 6);
        // Without a switch, the first one.
        assert_eq!(patch("[{ Id: 10, SubId: 3, Power: 5 }]")[8 + 6], 5);
    }

    #[test]
    fn some_values_can_be_written_with_their_names() {
        let patch = |fields: &str| {
            let yaml = format!("- {{ Id: 10, SubId: 3, {fields} }}");
            patch_attack_params_table(&fixture(), yaml.as_bytes(), &|| false)
        };
        assert_eq!(
            patch("Type: PierceArmor, RefactSelf: Nothing, RefactOther: Guard, AttackTrReaction: Attack, ReflectedHitBack: 5, HPDrain: 1").unwrap(),
            patch("Type: 1, RefactSelf: 2, RefactOther: 1, AttackTrReaction: 0, ReflectHitBack: 5, HpDrain: 1").unwrap()
        );
        assert!(patch("Type: Reflect").is_err());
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
        for invalid in [wrong_type, fixture()[..103].to_vec()] {
            assert!(matches!(
                patch_attack_params_table(&invalid, b"- { Id: 10, SubId: 3, Power: 4 }", &|| false),
                Err(ListPatchError::InvalidAttackTable(_))
            ));
        }
        for yaml in [
            b"[]".as_slice(),
            b"- { Id: 10, SubId: 3 }".as_slice(),
            b"- { Id: 12, SubId: 1, Power: 2 }".as_slice(),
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
