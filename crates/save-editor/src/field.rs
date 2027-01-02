//! What can be changed in a save.

use serde::Serialize;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use crate::bytes::{number, put_number};
use crate::error::{EditError, Result};

/// The new values, by the name of their field.
pub type Changes = BTreeMap<String, u32>;

/// How a value is written.
#[derive(Debug, Clone, Copy)]
enum Form {
    /// A number with this many bytes.
    Number(usize),
    /// One bit of a byte.
    Bit(u8),
    /// Two bits of a byte, from this one. The others are for something else.
    TwoBits(u8),
    /// A spell of KH1: its level, and a bit in each place where it is learned. Zero is not learned.
    Spell(u8, &'static [usize]),
}

/// A list with the numbers of the things that the player is using.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placed {
    pub(crate) start: usize,
    pub(crate) count: usize,
    /// The bytes of each number.
    pub(crate) size: usize,
}

impl Placed {
    /// How many times a number is there.
    fn times(self, data: &[u8], value: usize) -> u32 {
        let places = (0..self.count).map(|index| self.start + index * self.size);
        let used = places.filter(|at| number(data, *at, self.size) == u32::try_from(value).ok());
        u32::try_from(used.count()).unwrap_or_default()
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Field {
    id: String,
    label: &'static str,
    name: Option<&'static str>,
    /// The same value goes in all of them. The first one is what the player sees.
    at: Vec<usize>,
    form: Form,
    range: RangeInclusive<u32>,
    choices: &'static [(u32, &'static str)],
    /// The byte and the bit that say that the player has ever had it.
    known: Option<(usize, u8)>,
    /// Where it is when the player uses it, and its number there.
    placed: Option<(Placed, usize)>,
    /// Whether a save has it, when not all the ones of its game do.
    only: Option<fn(&[u8]) -> bool>,
}

#[derive(Debug, Clone)]
pub(crate) struct Section {
    id: &'static str,
    name: Option<&'static str>,
    fields: Vec<Field>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub value: u32,
    /// The interface has its text.
    pub label: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldView {
    pub id: String,
    /// The interface has its text. A field with a `name` does not need it.
    pub label: &'static str,
    /// The name that the game gives it, such as `Hi-Potion`.
    pub name: Option<&'static str>,
    pub value: u32,
    pub min: u32,
    pub max: u32,
    /// The only values that it can have. Empty when any number is right.
    pub choices: Vec<Choice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SectionView {
    /// The interface has its text.
    pub id: &'static str,
    /// Such as the name of a character.
    pub name: Option<&'static str>,
    pub fields: Vec<FieldView>,
}

impl Field {
    fn new(label: &'static str, at: &[usize], form: Form, range: RangeInclusive<u32>) -> Self {
        Self {
            id: label.to_owned(),
            label,
            name: None,
            at: at.to_vec(),
            form,
            range,
            choices: &[],
            known: None,
            placed: None,
            only: None,
        }
    }

    pub(crate) fn byte(label: &'static str, at: &[usize], range: RangeInclusive<u32>) -> Self {
        Self::new(label, at, Form::Number(1), range)
    }

    pub(crate) fn short(label: &'static str, at: &[usize], range: RangeInclusive<u32>) -> Self {
        Self::new(label, at, Form::Number(2), range)
    }

    pub(crate) fn long(label: &'static str, at: &[usize], range: RangeInclusive<u32>) -> Self {
        Self::new(label, at, Form::Number(4), range)
    }

    pub(crate) fn bit(label: &'static str, at: usize, bit: u8) -> Self {
        Self::new(label, &[at], Form::Bit(bit), 0..=1)
    }

    pub(crate) fn two_bits(label: &'static str, at: usize, first: u8) -> Self {
        Self::new(label, &[at], Form::TwoBits(first), 0..=3)
    }

    pub(crate) fn spell(at: usize, bit: u8, learned: &'static [usize]) -> Self {
        Self::new("level", &[at], Form::Spell(bit, learned), 0..=3)
    }

    pub(crate) fn one_of(mut self, choices: &'static [(u32, &'static str)]) -> Self {
        self.choices = choices;
        self
    }

    pub(crate) fn named(mut self, name: &'static str) -> Self {
        self.name = Some(name);
        self
    }

    pub(crate) fn known(mut self, at: usize, bit: u8) -> Self {
        self.known = Some((at, bit));
        self
    }

    pub(crate) fn placed(mut self, list: Placed, value: usize) -> Self {
        self.placed = Some((list, value));
        self
    }

    pub(crate) fn only(mut self, is_there: fn(&[u8]) -> bool) -> Self {
        self.only = Some(is_there);
        self
    }

    /// Makes it different from the same field of another character or item.
    pub(crate) fn of(mut self, owner: impl std::fmt::Display) -> Self {
        self.id = format!("{owner}.{}", self.id);
        self
    }

    fn is_in(&self, data: &[u8]) -> bool {
        self.only.is_none_or(|is_there| is_there(data))
    }

    fn read(&self, data: &[u8]) -> Option<u32> {
        let at = *self.at.first()?;
        match self.form {
            Form::Number(length) => number(data, at, length),
            Form::Bit(bit) => Some(u32::from(data.get(at)? >> bit & 1)),
            Form::TwoBits(first) => Some(u32::from(data.get(at)? >> first & 3)),
            Form::Spell(bit, learned) => {
                let learned = data.get(*learned.first()?)? >> bit & 1 == 1;
                Some(if learned { number(data, at, 1)? } else { 0 })
            }
        }
    }

    /// The player cannot have fewer than the ones that are in use.
    fn least(&self, data: &[u8]) -> u32 {
        let used = self.placed.map(|(list, value)| list.times(data, value));
        used.unwrap_or_default().max(*self.range.start())
    }

    fn write(&self, data: &mut [u8], value: u32) -> Result<()> {
        let is_right = if self.choices.is_empty() {
            (self.least(data)..=*self.range.end()).contains(&value)
        } else {
            self.choices.iter().any(|(choice, _)| *choice == value)
        };
        let written = is_right.then(|| self.put_all(data, value)).flatten();
        written.ok_or_else(|| EditError::Value(self.id.clone()))
    }

    fn put_all(&self, data: &mut [u8], value: u32) -> Option<()> {
        for at in &self.at {
            self.put(data, *at, value)?;
        }
        match self.known.filter(|_| value > 0) {
            Some((at, bit)) => mark(data, at, bit, true),
            None => Some(()),
        }
    }

    fn put(&self, data: &mut [u8], at: usize, value: u32) -> Option<()> {
        match self.form {
            Form::Number(length) => put_number(data, at, length, value),
            Form::Bit(bit) => mark(data, at, bit, value > 0),
            Form::TwoBits(first) => {
                let byte = data.get_mut(at)?;
                *byte = *byte & !(3 << first) | u8::try_from(value).ok()? << first;
                Some(())
            }
            Form::Spell(bit, learned) => {
                for place in learned {
                    mark(data, *place, bit, value > 0)?;
                }
                // The level is never zero, even when the spell is not learned.
                put_number(data, at, 1, value.max(1))
            }
        }
    }

    fn view(&self, data: &[u8]) -> Option<FieldView> {
        let choices = self.choices.iter();
        let choices = choices.map(|(value, label)| Choice {
            value: *value,
            label,
        });
        Some(FieldView {
            id: self.id.clone(),
            label: self.label,
            name: self.name,
            value: self.read(data)?,
            min: self.least(data),
            max: *self.range.end(),
            choices: choices.collect(),
        })
    }
}

fn mark(data: &mut [u8], at: usize, bit: u8, on: bool) -> Option<()> {
    let byte = data.get_mut(at)?;
    *byte = *byte & !(1 << bit) | u8::from(on) << bit;
    Some(())
}

impl Section {
    pub(crate) fn new(id: &'static str, fields: Vec<Field>) -> Self {
        Self {
            id,
            name: None,
            fields,
        }
    }

    pub(crate) fn named(mut self, name: &'static str) -> Self {
        self.name = Some(name);
        self
    }

    pub(crate) fn view(&self, data: &[u8]) -> SectionView {
        let fields = self.fields.iter().filter(|it| it.is_in(data));
        SectionView {
            id: self.id,
            name: self.name,
            fields: fields.filter_map(|it| it.view(data)).collect(),
        }
    }
}

pub(crate) fn change(sections: &[Section], data: &mut [u8], changes: &Changes) -> Result<()> {
    for (id, value) in changes {
        let mut fields = sections.iter().flat_map(|section| &section.fields);
        let field = fields
            .find(|field| field.id == *id && field.is_in(data))
            .ok_or_else(|| EditError::Value(id.clone()))?;
        field.write(data, *value)?;
    }
    Ok(())
}
