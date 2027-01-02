//! How many items of each kind the player has.

use crate::field::{Field, Section};

/// The games do not let the player have more.
pub(super) const MOST: u32 = 99;

/// The groups of the lists, in the order of the page.
const GROUPS: [&str; 15] = [
    "recovery",
    "boosts",
    "levels",
    "chips",
    "finishers",
    "spells",
    "abilities",
    "gears",
    "materials",
    "keyblades",
    "keyblade-versions",
    "staffs",
    "shields",
    "armor",
    "accessories",
];

/// A line of a list is the place of the item, its group and its name.
fn read(line: &'static str) -> Option<(usize, &'static str, &'static str)> {
    let mut words = line.splitn(3, ' ');
    let place = usize::from_str_radix(words.next()?, 16).ok()?;
    Some((place, words.next()?, words.next()?))
}

/// The inventory starts at `start` and has one byte for each item.
pub(super) fn sections(list: &'static str, start: usize) -> Vec<Section> {
    sections_with(list, |place| {
        Field::byte("count", &[start + place], 0..=MOST)
    })
}

/// The same when a game needs something more for each item.
pub(super) fn sections_with(list: &'static str, count: impl Fn(usize) -> Field) -> Vec<Section> {
    let items: Vec<_> = list.lines().filter_map(read).collect();
    let section = |group: &'static str| {
        let items = items.iter().filter(|(_, other, _)| *other == group);
        let fields: Vec<_> = items
            .map(|(place, _, name)| {
                let field = count(*place).named(name);
                field.of(format_args!("item.{place:03x}"))
            })
            .collect();
        (!fields.is_empty()).then(|| Section::new(group, fields))
    };
    GROUPS.into_iter().filter_map(section).collect()
}
