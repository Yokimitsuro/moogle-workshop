//! Writes the file of the game.

use crate::MAX_SPAWNPOINT_BYTES;
use crate::error::SpawnPointError;
use crate::schema::{Entity, EventActivator, Group, ReturnParameter, Signal, WalkPath};

pub(crate) struct Writer<'a, Cancel: Fn() -> bool> {
    output: Vec<u8>,
    cancel: &'a Cancel,
}

impl<'a, Cancel: Fn() -> bool> Writer<'a, Cancel> {
    pub(crate) fn new(cancel: &'a Cancel) -> Self {
        let output = Vec::new();
        Self { output, cancel }
    }

    pub(crate) fn file(mut self, groups: &[Group]) -> Result<Vec<u8>, SpawnPointError> {
        self.check()?;
        self.bytes(2_u32.to_le_bytes());
        self.bytes((groups.len() as u32).to_le_bytes());
        for group in groups {
            self.group(group)?;
        }
        self.check()?;
        Ok(self.output)
    }

    /// Called before every record.
    fn check(&self) -> Result<(), SpawnPointError> {
        if (self.cancel)() {
            return Err(SpawnPointError::Cancelled);
        }
        if self.output.len() > MAX_SPAWNPOINT_BYTES {
            return Err(SpawnPointError::OutputTooLarge);
        }
        Ok(())
    }

    fn bytes<const N: usize>(&mut self, bytes: [u8; N]) {
        self.output.extend(bytes);
    }

    fn count<T>(&mut self, values: &[T], field: &str) -> Result<(), SpawnPointError> {
        let count = i16::try_from(values.len()).map_err(|_| {
            SpawnPointError::InvalidSource(format!(
                "{field} exceeds the signed 16-bit record limit"
            ))
        })?;
        self.bytes(count.to_le_bytes());
        Ok(())
    }

    fn floats<const N: usize>(
        &mut self,
        values: [(f32, &'static str); N],
    ) -> Result<(), SpawnPointError> {
        for (value, field) in values {
            if !value.is_finite() {
                return Err(SpawnPointError::NonFinite(field));
            }
            self.bytes(value.to_le_bytes());
        }
        Ok(())
    }

    fn group(&mut self, group: &Group) -> Result<(), SpawnPointError> {
        self.check()?;
        self.bytes([group.r#type, group.flag]);
        self.bytes(group.id.to_le_bytes());
        self.count(&group.entities, "Entities")?;
        self.count(&group.event_activators, "EventActivators")?;
        self.count(&group.walk_path, "WalkPath")?;
        self.count(&group.return_parameters, "ReturnParameters")?;
        self.count(&group.signals, "Signals")?;
        self.bytes([0; 14]);
        let teleport = &group.teleport;
        self.bytes([
            teleport.place,
            teleport.door,
            teleport.world,
            teleport.unknown,
        ]);
        self.bytes(group.unk20.to_le_bytes());
        self.bytes(group.unk24.to_le_bytes());
        self.bytes([0; 4]);
        for entity in &group.entities {
            self.entity(entity)?;
        }
        for event in &group.event_activators {
            self.event(event)?;
        }
        for path in &group.walk_path {
            self.path(path)?;
        }
        for parameter in &group.return_parameters {
            self.return_parameter(parameter)?;
        }
        for signal in &group.signals {
            self.signal(signal)?;
        }
        Ok(())
    }

    fn entity(&mut self, entity: &Entity) -> Result<(), SpawnPointError> {
        self.check()?;
        self.bytes(entity.object_id.to_le_bytes());
        self.floats([
            (entity.position_x, "Entity.PositionX"),
            (entity.position_y, "Entity.PositionY"),
            (entity.position_z, "Entity.PositionZ"),
            (entity.rotation_x, "Entity.RotationX"),
            (entity.rotation_y, "Entity.RotationY"),
            (entity.rotation_z, "Entity.RotationZ"),
        ])?;
        self.bytes([entity.spawn_type, entity.spawn_argument]);
        self.bytes(entity.serial.to_le_bytes());
        self.bytes(entity.argument1.to_le_bytes());
        self.bytes(entity.argument2.to_le_bytes());
        self.bytes(entity.reaction_command.to_le_bytes());
        self.bytes(entity.spawn_delay.to_le_bytes());
        self.bytes(entity.command.to_le_bytes());
        self.bytes(entity.spawn_range.to_le_bytes());
        self.bytes([entity.level, entity.medal]);
        self.bytes([0; 14]);
        Ok(())
    }

    fn event(&mut self, event: &EventActivator) -> Result<(), SpawnPointError> {
        self.check()?;
        self.bytes(event.shape.to_le_bytes());
        self.bytes(event.option.to_le_bytes());
        self.floats([
            (event.position_x, "EventActivator.PositionX"),
            (event.position_y, "EventActivator.PositionY"),
            (event.position_z, "EventActivator.PositionZ"),
            (event.scale_x, "EventActivator.ScaleX"),
            (event.scale_y, "EventActivator.ScaleY"),
            (event.scale_z, "EventActivator.ScaleZ"),
            (event.rotation_x, "EventActivator.RotationX"),
            (event.rotation_y, "EventActivator.RotationY"),
            (event.rotation_z, "EventActivator.RotationZ"),
        ])?;
        self.bytes(event.flags.to_le_bytes());
        self.bytes(event.r#type.to_le_bytes());
        self.bytes([event.on_bg_group, event.off_bg_group]);
        self.bytes([0; 16]);
        Ok(())
    }

    fn path(&mut self, path: &WalkPath) -> Result<(), SpawnPointError> {
        self.check()?;
        self.bytes(path.serial.to_le_bytes());
        self.count(&path.positions, "WalkPath.Positions")?;
        self.bytes([path.flag, path.id, 0, 0]);
        for position in &path.positions {
            self.floats([
                (position.x, "WalkPath.Position.X"),
                (position.y, "WalkPath.Position.Y"),
                (position.z, "WalkPath.Position.Z"),
            ])?;
        }
        Ok(())
    }

    fn return_parameter(&mut self, parameter: &ReturnParameter) -> Result<(), SpawnPointError> {
        self.check()?;
        self.bytes([
            parameter.id,
            parameter.r#type,
            parameter.rate,
            parameter.entry_type,
        ]);
        self.bytes(parameter.argument04.to_le_bytes());
        self.bytes(parameter.argument08.to_le_bytes());
        self.bytes(parameter.argument0c.to_le_bytes());
        Ok(())
    }

    fn signal(&mut self, signal: &Signal) -> Result<(), SpawnPointError> {
        self.check()?;
        self.bytes(signal.signal_id.to_le_bytes());
        self.bytes(signal.argument.to_le_bytes());
        self.bytes([
            signal.action,
            signal.padding05,
            signal.padding06,
            signal.padding07,
        ]);
        Ok(())
    }
}
