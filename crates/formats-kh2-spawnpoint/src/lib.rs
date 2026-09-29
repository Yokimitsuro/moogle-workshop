//! Independent, bounded compilation of documented KH2 spawnpoint YAML.
//! This crate accepts declarative data only and never opens game files.

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::fmt;
use thiserror::Error;

/// Maximum accepted declarative spawnpoint source size.
pub const MAX_SPAWNPOINT_YAML_BYTES: usize = 8 * 1024 * 1024;
/// Maximum generated spawnpoint file size.
pub const MAX_SPAWNPOINT_BYTES: usize = 64 * 1024 * 1024;

const FILE_HEADER_BYTES: usize = 8;
const GROUP_HEADER_BYTES: usize = 44;
const ENTITY_BYTES: usize = 64;
const EVENT_ACTIVATOR_BYTES: usize = 64;
const WALK_PATH_HEADER_BYTES: usize = 8;
const POSITION_BYTES: usize = 12;
const RETURN_PARAMETER_BYTES: usize = 16;
const SIGNAL_BYTES: usize = 8;

/// Failure while validating or compiling a spawnpoint declaration.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SpawnPointError {
    #[error("spawnpoint YAML exceeds the bounded size limit")]
    SourceTooLarge,
    #[error("generated spawnpoint exceeds the bounded size limit")]
    OutputTooLarge,
    #[error("invalid spawnpoint YAML: {0}")]
    InvalidSource(String),
    #[error("spawnpoint field {0} contains a non-finite number")]
    NonFinite(&'static str),
    #[error("spawnpoint compilation cancelled")]
    Cancelled,
}

#[derive(Debug, Default)]
struct Group {
    r#type: u8,
    flag: u8,
    id: i16,
    teleport: Teleport,
    unk20: u32,
    unk24: u32,
    entities: Vec<Entity>,
    event_activators: Vec<EventActivator>,
    walk_path: Vec<WalkPath>,
    return_parameters: Vec<ReturnParameter>,
    signals: Vec<Signal>,
}

impl<'de> Deserialize<'de> for Group {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        const FIELDS: &[&str] = &[
            "Type",
            "Flag",
            "Id",
            "Teleport",
            "Unk20",
            "Unk24",
            "Entities",
            "EventActivators",
            "WalkPath",
            "ReturnParameters",
            "Signals",
        ];

        struct GroupVisitor;

        impl<'de> Visitor<'de> for GroupVisitor {
            type Value = Group;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a spawnpoint group mapping")
            }

            fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut group = Group::default();
                while let Some(field) = map.next_key::<String>()? {
                    match field.as_str() {
                        "Type" => group.r#type = map.next_value()?,
                        "Flag" => group.flag = map.next_value()?,
                        "Id" => group.id = map.next_value()?,
                        "Teleport" => group.teleport = map.next_value()?,
                        "Unk20" => group.unk20 = map.next_value()?,
                        "Unk24" => group.unk24 = map.next_value()?,
                        "Entities" => group.entities = map.next_value()?,
                        "EventActivators" => group.event_activators = map.next_value()?,
                        "WalkPath" => group.walk_path = map.next_value()?,
                        "ReturnParameters" => group.return_parameters = map.next_value()?,
                        "Signals" => group.signals = map.next_value()?,
                        _ => return Err(serde::de::Error::unknown_field(&field, FIELDS)),
                    }
                }
                Ok(group)
            }
        }

        deserializer.deserialize_map(GroupVisitor)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Teleport {
    #[serde(default)]
    place: u8,
    #[serde(default)]
    door: u8,
    #[serde(default)]
    world: u8,
    #[serde(default)]
    unknown: u8,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Entity {
    #[serde(default)]
    object_id: i32,
    #[serde(default)]
    position_x: f32,
    #[serde(default)]
    position_y: f32,
    #[serde(default)]
    position_z: f32,
    #[serde(default)]
    rotation_x: f32,
    #[serde(default)]
    rotation_y: f32,
    #[serde(default)]
    rotation_z: f32,
    #[serde(default)]
    spawn_type: u8,
    #[serde(default)]
    spawn_argument: u8,
    #[serde(default)]
    serial: i16,
    #[serde(default)]
    argument1: i32,
    #[serde(default)]
    argument2: i32,
    #[serde(default)]
    reaction_command: i16,
    #[serde(default)]
    spawn_delay: i16,
    #[serde(default)]
    command: i16,
    #[serde(default)]
    spawn_range: i16,
    #[serde(default)]
    level: u8,
    #[serde(default)]
    medal: u8,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct EventActivator {
    #[serde(default)]
    shape: i16,
    #[serde(default)]
    option: i16,
    #[serde(default)]
    position_x: f32,
    #[serde(default)]
    position_y: f32,
    #[serde(default)]
    position_z: f32,
    #[serde(default)]
    scale_x: f32,
    #[serde(default)]
    scale_y: f32,
    #[serde(default)]
    scale_z: f32,
    #[serde(default)]
    rotation_x: f32,
    #[serde(default)]
    rotation_y: f32,
    #[serde(default)]
    rotation_z: f32,
    #[serde(default)]
    flags: i32,
    #[serde(default)]
    r#type: i16,
    #[serde(default)]
    on_bg_group: u8,
    #[serde(default)]
    off_bg_group: u8,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct WalkPath {
    #[serde(default)]
    serial: i16,
    #[serde(default)]
    flag: u8,
    #[serde(default)]
    id: u8,
    #[serde(default)]
    positions: Vec<Position>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Position {
    #[serde(default)]
    x: f32,
    #[serde(default)]
    y: f32,
    #[serde(default)]
    z: f32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ReturnParameter {
    #[serde(default)]
    id: u8,
    #[serde(default)]
    r#type: u8,
    #[serde(default)]
    rate: u8,
    #[serde(default)]
    entry_type: u8,
    #[serde(default)]
    argument04: i32,
    #[serde(default)]
    argument08: i32,
    #[serde(default)]
    argument0c: i32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Signal {
    #[serde(default)]
    signal_id: u16,
    #[serde(default)]
    argument: u16,
    #[serde(default)]
    action: u8,
    #[serde(default)]
    padding05: u8,
    #[serde(default)]
    padding06: u8,
    #[serde(default)]
    padding07: u8,
}

fn cancelled(cancel: &impl Fn() -> bool) -> Result<(), SpawnPointError> {
    if cancel() {
        Err(SpawnPointError::Cancelled)
    } else {
        Ok(())
    }
}

fn count(value: usize, field: &'static str) -> Result<i16, SpawnPointError> {
    i16::try_from(value).map_err(|_| {
        SpawnPointError::InvalidSource(format!("{field} exceeds the signed 16-bit record limit"))
    })
}

fn checked_add(total: &mut usize, value: usize) -> Result<(), SpawnPointError> {
    *total = total
        .checked_add(value)
        .ok_or(SpawnPointError::OutputTooLarge)?;
    if *total > MAX_SPAWNPOINT_BYTES {
        return Err(SpawnPointError::OutputTooLarge);
    }
    Ok(())
}

fn finite(value: f32, field: &'static str) -> Result<f32, SpawnPointError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(SpawnPointError::NonFinite(field))
    }
}

fn push_u16(output: &mut Vec<u8>, value: u16) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn push_i16(output: &mut Vec<u8>, value: i16) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(output: &mut Vec<u8>, value: u32) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn push_i32(output: &mut Vec<u8>, value: i32) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn push_f32(output: &mut Vec<u8>, value: f32, field: &'static str) -> Result<(), SpawnPointError> {
    output.extend_from_slice(&finite(value, field)?.to_le_bytes());
    Ok(())
}

/// Compiles a bounded declarative spawnpoint source into the version-two
/// binary layout stored in a type-12 area archive entry.
pub fn compile_spawnpoint(
    yaml: &[u8],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<u8>, SpawnPointError> {
    cancelled(cancel)?;
    if yaml.len() > MAX_SPAWNPOINT_YAML_BYTES {
        return Err(SpawnPointError::SourceTooLarge);
    }
    let groups: Vec<Group> = serde_yaml_ng::from_slice(yaml)
        .map_err(|error| SpawnPointError::InvalidSource(error.to_string()))?;
    let group_count = u32::try_from(groups.len()).map_err(|_| SpawnPointError::OutputTooLarge)?;

    let mut output_size = FILE_HEADER_BYTES;
    for group in &groups {
        cancelled(cancel)?;
        count(group.entities.len(), "Entities")?;
        count(group.event_activators.len(), "EventActivators")?;
        count(group.walk_path.len(), "WalkPath")?;
        count(group.return_parameters.len(), "ReturnParameters")?;
        count(group.signals.len(), "Signals")?;
        checked_add(&mut output_size, GROUP_HEADER_BYTES)?;
        checked_add(
            &mut output_size,
            group
                .entities
                .len()
                .checked_mul(ENTITY_BYTES)
                .ok_or(SpawnPointError::OutputTooLarge)?,
        )?;
        checked_add(
            &mut output_size,
            group
                .signals
                .len()
                .checked_mul(SIGNAL_BYTES)
                .ok_or(SpawnPointError::OutputTooLarge)?,
        )?;
        checked_add(
            &mut output_size,
            group
                .event_activators
                .len()
                .checked_mul(EVENT_ACTIVATOR_BYTES)
                .ok_or(SpawnPointError::OutputTooLarge)?,
        )?;
        checked_add(
            &mut output_size,
            group
                .return_parameters
                .len()
                .checked_mul(RETURN_PARAMETER_BYTES)
                .ok_or(SpawnPointError::OutputTooLarge)?,
        )?;
        for path in &group.walk_path {
            count(path.positions.len(), "WalkPath.Positions")?;
            checked_add(&mut output_size, WALK_PATH_HEADER_BYTES)?;
            checked_add(
                &mut output_size,
                path.positions
                    .len()
                    .checked_mul(POSITION_BYTES)
                    .ok_or(SpawnPointError::OutputTooLarge)?,
            )?;
        }
    }

    let mut output = Vec::with_capacity(output_size);
    push_u32(&mut output, 2);
    push_u32(&mut output, group_count);
    for group in groups {
        cancelled(cancel)?;
        output.push(group.r#type);
        output.push(group.flag);
        push_i16(&mut output, group.id);
        push_i16(&mut output, count(group.entities.len(), "Entities")?);
        push_i16(
            &mut output,
            count(group.event_activators.len(), "EventActivators")?,
        );
        push_i16(&mut output, count(group.walk_path.len(), "WalkPath")?);
        push_i16(
            &mut output,
            count(group.return_parameters.len(), "ReturnParameters")?,
        );
        push_i16(&mut output, count(group.signals.len(), "Signals")?);
        push_i16(&mut output, 0);
        output.extend_from_slice(&[0; 12]);
        output.extend_from_slice(&[
            group.teleport.place,
            group.teleport.door,
            group.teleport.world,
            group.teleport.unknown,
        ]);
        push_u32(&mut output, group.unk20);
        push_u32(&mut output, group.unk24);
        push_u32(&mut output, 0);

        for entity in group.entities {
            cancelled(cancel)?;
            push_i32(&mut output, entity.object_id);
            push_f32(&mut output, entity.position_x, "Entity.PositionX")?;
            push_f32(&mut output, entity.position_y, "Entity.PositionY")?;
            push_f32(&mut output, entity.position_z, "Entity.PositionZ")?;
            push_f32(&mut output, entity.rotation_x, "Entity.RotationX")?;
            push_f32(&mut output, entity.rotation_y, "Entity.RotationY")?;
            push_f32(&mut output, entity.rotation_z, "Entity.RotationZ")?;
            output.push(entity.spawn_type);
            output.push(entity.spawn_argument);
            push_i16(&mut output, entity.serial);
            push_i32(&mut output, entity.argument1);
            push_i32(&mut output, entity.argument2);
            push_i16(&mut output, entity.reaction_command);
            push_i16(&mut output, entity.spawn_delay);
            push_i16(&mut output, entity.command);
            push_i16(&mut output, entity.spawn_range);
            output.push(entity.level);
            output.push(entity.medal);
            output.extend_from_slice(&[0; 14]);
        }
        for event in group.event_activators {
            cancelled(cancel)?;
            push_i16(&mut output, event.shape);
            push_i16(&mut output, event.option);
            push_f32(&mut output, event.position_x, "EventActivator.PositionX")?;
            push_f32(&mut output, event.position_y, "EventActivator.PositionY")?;
            push_f32(&mut output, event.position_z, "EventActivator.PositionZ")?;
            push_f32(&mut output, event.scale_x, "EventActivator.ScaleX")?;
            push_f32(&mut output, event.scale_y, "EventActivator.ScaleY")?;
            push_f32(&mut output, event.scale_z, "EventActivator.ScaleZ")?;
            push_f32(&mut output, event.rotation_x, "EventActivator.RotationX")?;
            push_f32(&mut output, event.rotation_y, "EventActivator.RotationY")?;
            push_f32(&mut output, event.rotation_z, "EventActivator.RotationZ")?;
            push_i32(&mut output, event.flags);
            push_i16(&mut output, event.r#type);
            output.extend_from_slice(&[event.on_bg_group, event.off_bg_group]);
            output.extend_from_slice(&[0; 16]);
        }
        for path in group.walk_path {
            cancelled(cancel)?;
            push_i16(&mut output, path.serial);
            push_i16(
                &mut output,
                count(path.positions.len(), "WalkPath.Positions")?,
            );
            output.extend_from_slice(&[path.flag, path.id, 0, 0]);
            for position in path.positions {
                push_f32(&mut output, position.x, "WalkPath.Position.X")?;
                push_f32(&mut output, position.y, "WalkPath.Position.Y")?;
                push_f32(&mut output, position.z, "WalkPath.Position.Z")?;
            }
        }
        for parameter in group.return_parameters {
            cancelled(cancel)?;
            output.extend_from_slice(&[
                parameter.id,
                parameter.r#type,
                parameter.rate,
                parameter.entry_type,
            ]);
            push_i32(&mut output, parameter.argument04);
            push_i32(&mut output, parameter.argument08);
            push_i32(&mut output, parameter.argument0c);
        }
        for signal in group.signals {
            cancelled(cancel)?;
            push_u16(&mut output, signal.signal_id);
            push_u16(&mut output, signal.argument);
            output.extend_from_slice(&[
                signal.action,
                signal.padding05,
                signal.padding06,
                signal.padding07,
            ]);
        }
    }
    debug_assert_eq!(output.len(), output_size);
    cancelled(cancel)?;
    Ok(output)
}

#[cfg(test)]
mod tests;
