//! The YAML of a file: groups of enemies and objects, with what makes them appear.

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::fmt;

#[derive(Debug, Default)]
pub(crate) struct Group {
    pub(crate) r#type: u8,
    pub(crate) flag: u8,
    pub(crate) id: i16,
    pub(crate) teleport: Teleport,
    pub(crate) unk20: u32,
    pub(crate) unk24: u32,
    pub(crate) entities: Vec<Entity>,
    pub(crate) event_activators: Vec<EventActivator>,
    pub(crate) walk_path: Vec<WalkPath>,
    pub(crate) return_parameters: Vec<ReturnParameter>,
    pub(crate) signals: Vec<Signal>,
}

/// Some mods repeat a field, and then the last one counts.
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
#[serde(rename_all = "PascalCase", deny_unknown_fields, default)]
pub(crate) struct Teleport {
    pub(crate) place: u8,
    pub(crate) door: u8,
    pub(crate) world: u8,
    pub(crate) unknown: u8,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields, default)]
pub(crate) struct Entity {
    pub(crate) object_id: i32,
    pub(crate) position_x: f32,
    pub(crate) position_y: f32,
    pub(crate) position_z: f32,
    pub(crate) rotation_x: f32,
    pub(crate) rotation_y: f32,
    pub(crate) rotation_z: f32,
    pub(crate) spawn_type: u8,
    pub(crate) spawn_argument: u8,
    pub(crate) serial: i16,
    pub(crate) argument1: i32,
    pub(crate) argument2: i32,
    pub(crate) reaction_command: i16,
    pub(crate) spawn_delay: i16,
    pub(crate) command: i16,
    pub(crate) spawn_range: i16,
    pub(crate) level: u8,
    pub(crate) medal: u8,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields, default)]
pub(crate) struct EventActivator {
    pub(crate) shape: i16,
    pub(crate) option: i16,
    pub(crate) position_x: f32,
    pub(crate) position_y: f32,
    pub(crate) position_z: f32,
    pub(crate) scale_x: f32,
    pub(crate) scale_y: f32,
    pub(crate) scale_z: f32,
    pub(crate) rotation_x: f32,
    pub(crate) rotation_y: f32,
    pub(crate) rotation_z: f32,
    pub(crate) flags: i32,
    pub(crate) r#type: i16,
    pub(crate) on_bg_group: u8,
    pub(crate) off_bg_group: u8,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields, default)]
pub(crate) struct WalkPath {
    pub(crate) serial: i16,
    pub(crate) flag: u8,
    pub(crate) id: u8,
    pub(crate) positions: Vec<Position>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields, default)]
pub(crate) struct Position {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) z: f32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields, default)]
pub(crate) struct ReturnParameter {
    pub(crate) id: u8,
    pub(crate) r#type: u8,
    pub(crate) rate: u8,
    pub(crate) entry_type: u8,
    pub(crate) argument04: i32,
    pub(crate) argument08: i32,
    pub(crate) argument0c: i32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields, default)]
pub(crate) struct Signal {
    pub(crate) signal_id: u16,
    pub(crate) argument: u16,
    pub(crate) action: u8,
    pub(crate) padding05: u8,
    pub(crate) padding06: u8,
    pub(crate) padding07: u8,
}
