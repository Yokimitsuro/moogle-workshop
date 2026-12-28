//! Names of the worlds, as they are written in a patch.

/// The number of a world. Capital letters and spaces do not matter.
pub(crate) fn world_number(name: &str) -> Option<u8> {
    let name = name
        .chars()
        .filter(|character| !character.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect::<String>();
    Some(match name.as_str() {
        "zz" | "worldzz" => 0,
        "endofsea" => 1,
        "twilighttown" => 2,
        "destinyisland" => 3,
        "hollowbastion" => 4,
        "beastscastle" => 5,
        "olympuscoliseum" => 6,
        "agrabah" => 7,
        "thelandofdragons" => 8,
        "hundredacrewood" | "100acrewood" => 9,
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
