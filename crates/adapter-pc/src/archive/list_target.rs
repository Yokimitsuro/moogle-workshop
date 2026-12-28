//! Where KH2 keeps each data table inside its archives.

use moogle_domain::{ArchiveEntrySelector, ListPatchKind};

/// Whether `target`, `ancestors` and `selector` lead to the table that `kind` changes.
/// `ancestors` are the archives between the file and the entry.
pub(super) fn is_list_table(
    kind: ListPatchKind,
    target: &str,
    ancestors: &[ArchiveEntrySelector],
    selector: &ArchiveEntrySelector,
) -> bool {
    let file = |name: &str| target.eq_ignore_ascii_case(name);
    let entry = |entry_kind: u16, name: &[u8; 4]| {
        *selector
            == ArchiveEntrySelector::Named {
                kind: entry_kind,
                name: *name,
            }
    };
    let system = |name| file("03system.bin") && entry(2, name);
    let battle = |name| file("00battle.bin") && entry(2, name);
    let top = ancestors.is_empty();
    let preferences = ancestors
        == [ArchiveEntrySelector::Named {
            kind: 1,
            name: *b"pref",
        }];
    match kind {
        // These are whole files.
        ListPatchKind::Kh1ArdResource
        | ListPatchKind::Kh2ObjectEntry
        | ListPatchKind::Kh2Selection
        | ListPatchKind::Kh2Jigsaw => false,

        ListPatchKind::Kh2Treasure => entry(2, b"trsr"),
        ListPatchKind::Kh2LocalSet => {
            file("07localset.bin") && matches!(selector, ArchiveEntrySelector::Position(4))
        }
        ListPatchKind::Kh2Libretto => libretto_selector_matches(target, selector),
        ListPatchKind::Kh2SoundInfo => {
            top && file("12soundinfo.bar") && sound_info_selector_matches(selector)
        }
        ListPatchKind::Kh2Place => top && place_selector_matches(target, selector),

        ListPatchKind::Kh2Command => system(b"cmd\0"),
        ListPatchKind::Kh2Skeleton => system(b"sklt"),
        ListPatchKind::Kh2Item => system(b"item"),
        ListPatchKind::Kh2Shop => system(b"shop"),
        ListPatchKind::Kh2Went => top && system(b"went"),
        ListPatchKind::Kh2Member => top && system(b"memt"),
        ListPatchKind::Kh2AreaInfo => top && system(b"arif"),
        ListPatchKind::Kh2SystemParams => preferences && system(b"sstm"),
        ListPatchKind::Kh2Fmab => preferences && system(b"fmab"),
        ListPatchKind::Kh2PartyParams => preferences && system(b"prty"),

        ListPatchKind::Kh2FormLevel => battle(b"fmlv"),
        ListPatchKind::Kh2LevelParams => battle(b"lvpm"),
        ListPatchKind::Kh2LevelUp => battle(b"lvup"),
        ListPatchKind::Kh2Bonus => battle(b"bons"),
        ListPatchKind::Kh2Prize => battle(b"przt"),
        ListPatchKind::Kh2BattleLevel => battle(b"btlv"),
        ListPatchKind::Kh2Magic => battle(b"magc"),
        ListPatchKind::Kh2Limit => battle(b"limt"),
        ListPatchKind::Kh2Voice => battle(b"vtbl"),
        ListPatchKind::Kh2EnemyParams => battle(b"enmp"),
        ListPatchKind::Kh2PlayerParams => top && battle(b"plrp"),
        ListPatchKind::Kh2AttackParams => top && battle(b"atkp"),

        ListPatchKind::Kh2SynthesisRecipe => top && file("mixdata.bar") && entry(45, b"reci"),
        ListPatchKind::Kh2SynthesisCondition => top && file("mixdata.bar") && entry(45, b"cond"),
        ListPatchKind::Kh2SynthesisLevel => top && file("mixdata.bar") && entry(45, b"leve"),
    }
}

fn libretto_selector_matches(target: &str, selector: &ArchiveEntrySelector) -> bool {
    let target = target.to_ascii_lowercase();
    let Some(world) = target
        .strip_prefix("libretto-")
        .and_then(|value| value.strip_suffix(".bar"))
    else {
        return false;
    };
    let world = world.as_bytes();
    if world.len() != 2 || !world.iter().all(u8::is_ascii_lowercase) {
        return false;
    }
    matches!(
        selector,
        ArchiveEntrySelector::Named {
            kind: 2,
            name
        } if *name == [world[0], world[1], 0, 0]
    )
}

fn sound_info_selector_matches(selector: &ArchiveEntrySelector) -> bool {
    let ArchiveEntrySelector::Named {
        kind: 2,
        name: [first, second, 0, 0],
    } = selector
    else {
        return false;
    };
    const WORLD_CODES: [[u8; 2]; 19] = [
        *b"zz", *b"es", *b"tt", *b"di", *b"hb", *b"bb", *b"he", *b"al", *b"mu", *b"po", *b"lk",
        *b"lm", *b"dc", *b"wi", *b"nm", *b"wm", *b"ca", *b"tr", *b"eh",
    ];
    WORLD_CODES.contains(&[*first, *second])
}

fn place_selector_matches(target: &str, selector: &ArchiveEntrySelector) -> bool {
    let target = target.to_ascii_lowercase();
    let Some(language) = target
        .strip_prefix("msg/")
        .and_then(|value| value.strip_suffix("/place.bin"))
    else {
        return false;
    };
    if !matches!(language, "jp" | "us" | "fr" | "gr" | "it" | "sp") {
        return false;
    }
    sound_info_selector_matches(selector)
}
