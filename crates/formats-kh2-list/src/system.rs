use super::{ListPatchError, MAX_PATCH_BYTES, MAX_TABLE_BYTES, cancelled};
use serde::Deserialize;

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 380;
const TABLE_BYTES: usize = HEADER_BYTES + ENTRY_BYTES;

macro_rules! system_fields {
    ($macro:ident) => {
        $macro! {
            (ceiling_stop, "CeilingStop", f32, 0),
            (ceiling_disable_command_time, "CeilingDisableCommandTime", f32, 4),
            (hange_range_h, "HangeRangeH", f32, 8),
            (hange_range_l, "HangeRangeL", f32, 12),
            (hang_range_xz, "HangRangeXZ", f32, 16),
            (fall_max, "FallMax", f32, 20),
            (blow_brake_xz, "BlowBrakeXZ", f32, 24),
            (blow_min_xz, "BlowMinXZ", f32, 28),
            (blow_brake_up, "BlowBrakeUp", f32, 32),
            (blow_up, "BlowUp", f32, 36),
            (blow_speed, "BlowSpeed", f32, 40),
            (blow_to_hit_back, "BlowToHitBack", f32, 44),
            (hit_back, "HitBack", f32, 48),
            (hit_back_small, "HitBackSmall", f32, 52),
            (hit_back_to_jump, "HitBackToJump", f32, 56),
            (fly_blow_brake, "FlyBlowBrake", f32, 60),
            (fly_blow_stop, "FlyBlowStop", f32, 64),
            (fly_blow_up_adjust, "FlyBlowUpAdjust", f32, 68),
            (magic_jump, "MagicJump", f32, 72),
            (lock_on_range, "LockOnRange", f32, 76),
            (lock_on_release_range, "LockOnReleaseRange", f32, 80),
            (stun_recov, "StunRecov", f32, 84),
            (stun_recov_hp, "StunRecovHp", f32, 88),
            (stun_relax, "StunRelax", f32, 92),
            (drive_zako, "DriveZako", f32, 96),
            (change_time_zako, "ChangeTimeZako", f32, 100),
            (drive_time, "DriveTime", f32, 104),
            (drive_time_relax, "DriveTimeRelax", f32, 108),
            (change_time_add_rate, "ChangeTimeAddRate", f32, 112),
            (change_time_sub_rate, "ChangeTimeSubRate", f32, 116),
            (mp_drive_rate, "MpDriveRate", f32, 120),
            (mp_to_mp_drive, "MpToMpDrive", f32, 124),
            (summon_time_relax, "SummonTimeRelax", f32, 128),
            (summon_pray_time, "SummonPrayTime", f32, 132),
            (summon_pray_time_skip, "SummonPrayTimeSkip", f32, 136),
            (anti_form_drive_count, "AntiFormDriveCount", i32, 140),
            (anti_form_sub_count, "AntiFormSubCount", i32, 144),
            (anti_form_damage_rate, "AntiFormDamageRate", f32, 148),
            (final_form_rate, "FinalFormRate", f32, 152),
            (final_form_mul_rate, "FinalFormMulRate", f32, 156),
            (final_form_max_rate, "FinalFormMaxRate", f32, 160),
            (final_form_sub_count, "FinalFormSubCount", i32, 164),
            (attack_distance_to_speed, "AttackDistanceToSpeed", f32, 168),
            (al_carpet_dash_inner, "AlCarpetDashInner", f32, 172),
            (al_carpet_dash_delay, "AlCarpetDashDelay", f32, 176),
            (al_carpet_dash_acceleration, "AlCarpetDashAcceleration", f32, 180),
            (al_carpet_dash_brake, "AlCarpetDashBrake", f32, 184),
            (lk_dash_drift_inner, "LkDashDriftInner", f32, 188),
            (lk_dash_drift_time, "LkDashDriftTime", f32, 192),
            (lk_dash_acceleration_drift, "LkDashAccelerationDrift", f32, 196),
            (lk_dash_acceleration_stop, "LkDashAccelerationStop", f32, 200),
            (lk_dash_drift_speed, "LkDashDriftSpeed", f32, 204),
            (lk_magic_jump, "LkMagicJump", f32, 208),
            (mickey_charge_wait, "MickeyChargeWait", f32, 212),
            (mickey_down_rate, "MickeyDownRate", f32, 216),
            (mickey_min_rate, "MickeyMinRate", f32, 220),
            (lm_swim_speed, "LmSwimSpeed", f32, 224),
            (lm_swim_control, "LmSwimControl", f32, 228),
            (lm_swim_acceleration, "LmSwimAcceleration", f32, 232),
            (lm_dolphin_acceleration, "LmDolphinAcceleration", f32, 236),
            (lm_dolphin_speed_max, "LmDolphinSpeedMax", f32, 240),
            (lm_dolphin_speed_min, "LmDolphinSpeedMin", f32, 244),
            (lm_dolphin_speed_max_distance, "LmDolphinSpeedMaxDistance", f32, 248),
            (lm_dolphin_speed_min_distance, "LmDolphinSpeedMinDistance", f32, 252),
            (lm_dolphin_rotation_max, "LmDolphinRotationMax", f32, 256),
            (lm_dolphin_rotation_dist, "LmDolphinRotationDist", f32, 260),
            (lm_dolphin_rotation_max_distance, "LmDolphinRotationMaxDistance", f32, 264),
            (lm_dolphin_distance_to_time, "LmDolphinDistanceToTime", f32, 268),
            (lm_dolphin_time_max, "LmDolphinTimeMax", f32, 272),
            (lm_dolphin_time_min, "LmDolphinTimeMin", f32, 276),
            (lm_dolphin_near_speed, "LmDolphinNearSpeed", f32, 280),
            (drive_berserk_attack, "DriveBerserkAttack", i32, 284),
            (mp_haste, "MpHaste", f32, 288),
            (mp_hastera, "MpHastera", f32, 292),
            (mp_hastega, "MpHastega", f32, 296),
            (draw_range, "DrawRange", f32, 300),
            (combo_damage_up, "ComboDamageUp", i32, 304),
            (reaction_damage_up, "ReactionDamageUp", i32, 308),
            (damage_drive, "DamageDrive", f32, 312),
            (drive_boost, "DriveBoost", f32, 316),
            (form_boost, "FormBoost", f32, 320),
            (exp_chance, "ExpChance", f32, 324),
            (defender, "Defender", i32, 328),
            (element_up, "ElementUp", i32, 332),
            (damage_aspir, "DamageAspir", f32, 336),
            (hyper_heal, "HyperHeal", f32, 340),
            (combination_boost, "CombinationBoost", f32, 344),
            (prize_up, "PrizeUp", f32, 348),
            (luck_up, "LuckUp", f32, 352),
            (item_up, "ItemUp", i32, 356),
            (auto_heal, "AutoHeal", f32, 360),
            (summon_boost, "SummonBoost", f32, 364),
            (drive_convert, "DriveConvert", f32, 368),
            (defense_master, "DefenseMaster", f32, 372),
            (defense_master_ratio, "DefenseMasterRatio", i32, 376)
        }
    };
}

macro_rules! define_system_edit {
    ($(($field:ident, $yaml:literal, $ty:ty, $offset:expr)),+ $(,)?) => {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct SystemEdit {
            $(
                #[serde(default, rename = $yaml)]
                $field: Option<$ty>,
            )+
        }

        impl SystemEdit {
            fn changes_record(&self) -> bool {
                false $(|| self.$field.is_some())+
            }

            fn validate(&self) -> Result<(), ListPatchError> {
                $(
                    if let Some(value) = self.$field {
                        SystemValue::validate(value, $yaml)?;
                    }
                )+
                Ok(())
            }

            fn apply(self, output: &mut [u8], cancel: &impl Fn() -> bool) -> Result<(), ListPatchError> {
                $(
                    cancelled(cancel)?;
                    if let Some(value) = self.$field {
                        SystemValue::write(value, output, HEADER_BYTES + $offset);
                    }
                )+
                Ok(())
            }
        }
    };
}

system_fields!(define_system_edit);

trait SystemValue: Copy {
    fn validate(self, field: &'static str) -> Result<(), ListPatchError>;
    fn write(self, output: &mut [u8], offset: usize);
}

impl SystemValue for f32 {
    fn validate(self, field: &'static str) -> Result<(), ListPatchError> {
        if self.is_finite() {
            Ok(())
        } else {
            Err(ListPatchError::InvalidSystemPatch(format!(
                "{field} must be finite"
            )))
        }
    }

    fn write(self, output: &mut [u8], offset: usize) {
        output[offset..offset + 4].copy_from_slice(&self.to_le_bytes());
    }
}

impl SystemValue for i32 {
    fn validate(self, _field: &'static str) -> Result<(), ListPatchError> {
        Ok(())
    }

    fn write(self, output: &mut [u8], offset: usize) {
        output[offset..offset + 4].copy_from_slice(&self.to_le_bytes());
    }
}

/// Applies a bounded partial YAML edit to the single KH2 system-parameter record.
///
/// The table must contain the documented one-pointer header and one exact
/// 380-byte record. Omitted fields and the header are preserved byte-for-byte;
/// the patch cannot append, resize, or address another record.
pub fn patch_system_params_table(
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
    if original.len() != TABLE_BYTES {
        return Err(ListPatchError::InvalidSystemTable(
            "expected one exact 380-byte record",
        ));
    }
    if u32::from_le_bytes(original[..4].try_into().expect("fixed header")) != 1 {
        return Err(ListPatchError::InvalidSystemTable(
            "unexpected pointer count",
        ));
    }
    if u32::from_le_bytes(original[4..8].try_into().expect("fixed header")) != HEADER_BYTES as u32 {
        return Err(ListPatchError::InvalidSystemTable(
            "unexpected record pointer",
        ));
    }

    let edit: SystemEdit = serde_yaml_ng::from_slice(patch_yaml)
        .map_err(|error| ListPatchError::InvalidSystemPatch(error.to_string()))?;
    if !edit.changes_record() {
        return Err(ListPatchError::InvalidSystemPatch(
            "at least one system-parameter field is required".into(),
        ));
    }
    edit.validate()?;
    cancelled(cancel)?;

    let mut output = original.to_vec();
    edit.apply(&mut output, cancel)?;
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0_u8; TABLE_BYTES];
        bytes[..4].copy_from_slice(&1_u32.to_le_bytes());
        bytes[4..8].copy_from_slice(&(HEADER_BYTES as u32).to_le_bytes());
        for (index, byte) in bytes[HEADER_BYTES..].iter_mut().enumerate() {
            *byte = (index % 251) as u8;
        }
        bytes
    }

    trait SampleValue {
        fn yaml(offset: usize) -> String;
        fn bytes(offset: usize) -> [u8; 4];
    }

    impl SampleValue for f32 {
        fn yaml(offset: usize) -> String {
            format!("{}", offset as f32 + 0.25)
        }

        fn bytes(offset: usize) -> [u8; 4] {
            (offset as f32 + 0.25).to_le_bytes()
        }
    }

    impl SampleValue for i32 {
        fn yaml(offset: usize) -> String {
            format!("-{}", offset as i32 + 7)
        }

        fn bytes(offset: usize) -> [u8; 4] {
            (-(offset as i32 + 7)).to_le_bytes()
        }
    }

    #[test]
    fn patches_selected_fields_and_preserves_every_omitted_byte() {
        let original = fixture();
        let output = patch_system_params_table(
            &original,
            b"CeilingStop: 1.5\nAntiFormDriveCount: -4\nDefenseMasterRatio: 9\n",
            &|| false,
        )
        .unwrap();

        let mut expected = original;
        expected[8..12].copy_from_slice(&1.5_f32.to_le_bytes());
        expected[148..152].copy_from_slice(&(-4_i32).to_le_bytes());
        expected[384..388].copy_from_slice(&9_i32.to_le_bytes());
        assert_eq!(output, expected);
    }

    #[test]
    fn maps_every_documented_yaml_field_to_its_exact_word() {
        macro_rules! verify_fields {
            ($(($field:ident, $yaml:literal, $ty:ty, $offset:expr)),+ $(,)?) => {{
                let mut yaml = String::new();
                $(
                    yaml.push_str($yaml);
                    yaml.push_str(": ");
                    yaml.push_str(&<$ty as SampleValue>::yaml($offset));
                    yaml.push('\n');
                )+
                let output = patch_system_params_table(&fixture(), yaml.as_bytes(), &|| false).unwrap();
                $(
                    assert_eq!(
                        &output[HEADER_BYTES + $offset..HEADER_BYTES + $offset + 4],
                        &<$ty as SampleValue>::bytes($offset),
                        "{}",
                        $yaml
                    );
                )+
            }};
        }

        system_fields!(verify_fields);
    }

    #[test]
    fn rejects_every_truncation_and_noncanonical_header() {
        let original = fixture();
        for length in 0..TABLE_BYTES {
            assert!(matches!(
                patch_system_params_table(&original[..length], b"CeilingStop: 1", &|| false),
                Err(ListPatchError::InvalidSystemTable(_))
            ));
        }

        let mut wrong_count = original.clone();
        wrong_count[..4].copy_from_slice(&2_u32.to_le_bytes());
        let mut wrong_pointer = original.clone();
        wrong_pointer[4..8].copy_from_slice(&12_u32.to_le_bytes());
        let mut trailing = original;
        trailing.push(0);
        for invalid in [wrong_count, wrong_pointer, trailing] {
            assert!(matches!(
                patch_system_params_table(&invalid, b"CeilingStop: 1", &|| false),
                Err(ListPatchError::InvalidSystemTable(_))
            ));
        }
    }

    #[test]
    fn rejects_invalid_patches_limits_and_cancellation() {
        for yaml in [
            "{}",
            "Unknown: 1",
            "CeilingStop: .nan",
            "CeilingStop: .inf",
            "AntiFormDriveCount: 2147483648",
        ] {
            assert!(
                matches!(
                    patch_system_params_table(&fixture(), yaml.as_bytes(), &|| false),
                    Err(ListPatchError::InvalidSystemPatch(_))
                ),
                "{yaml}"
            );
        }
        assert_eq!(
            patch_system_params_table(&fixture(), b"CeilingStop: 1", &|| true),
            Err(ListPatchError::Cancelled)
        );
        assert_eq!(
            patch_system_params_table(&vec![0; MAX_TABLE_BYTES + 1], b"CeilingStop: 1", &|| false),
            Err(ListPatchError::TableTooLarge)
        );
        assert_eq!(
            patch_system_params_table(&fixture(), &vec![b'a'; MAX_PATCH_BYTES + 1], &|| false),
            Err(ListPatchError::PatchTooLarge)
        );

        let checks = Cell::new(0_u32);
        let result = patch_system_params_table(
            &fixture(),
            b"CeilingStop: 1\nCeilingDisableCommandTime: 2\n",
            &|| {
                let next = checks.get() + 1;
                checks.set(next);
                next > 4
            },
        );
        assert_eq!(result, Err(ListPatchError::Cancelled));
    }
}
