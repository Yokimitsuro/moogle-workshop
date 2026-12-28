use super::*;
use moogle_adapter_api::AdapterError;
use moogle_domain::{
    ArchiveEntryAction, ArchiveEntryRecipe, ArchiveEntrySelector, ArchiveFormat, ArchiveRecipe,
    AssetPartition, ListPatchKind, MessageLanguage, MessagePatchKind, ModId, PatchOperation,
    VirtualPath,
};
use moogle_formats_bar::{Selector as BarSelector, read_directory, read_entry_bounded};
use moogle_formats_pc_package::path_hash;
use moogle_transaction::TransactionState;
use std::fs;
use std::io::{Cursor, Read, Seek, SeekFrom};

fn put(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn fixture_pair(base: &str) -> (Vec<u8>, Vec<u8>) {
    let mut pkg = vec![0; 112];
    put(&mut pkg, 0, 4);
    put(&mut pkg, 4, 1);
    put(&mut pkg, 8, u32::MAX);
    put(&mut pkg, 12, 0x91827364);
    pkg[16..25].copy_from_slice(b"voice.bin");
    put(&mut pkg, 48, 68);
    put(&mut pkg, 52, 23);
    put(&mut pkg, 56, 20);
    put(&mut pkg, 60, u32::MAX);
    pkg[64..80].fill(0xa1);
    pkg[80..112].fill(0xb2);
    let mut hed = vec![0; 32];
    hed[..16].copy_from_slice(&path_hash(base));
    put(&mut hed, 24, 112);
    put(&mut hed, 28, 4);
    (hed, pkg)
}

fn bar_fixture() -> Vec<u8> {
    let mut bytes = vec![0; 260];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 2);
    bytes[16..18].copy_from_slice(&1_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"ONE0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, 4);
    bytes[32..34].copy_from_slice(&2_u16.to_le_bytes());
    bytes[36..40].copy_from_slice(b"TWO0");
    put(&mut bytes, 40, 256);
    put(&mut bytes, 44, 4);
    bytes[128..132].copy_from_slice(b"old1");
    bytes[256..260].copy_from_slice(b"old2");
    bytes
}

fn model_texture_bar_fixture() -> Vec<u8> {
    let mut bytes = vec![0; 267];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 2);
    bytes[16..18].copy_from_slice(&4_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"MDL0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, 9);
    bytes[32..34].copy_from_slice(&7_u16.to_le_bytes());
    bytes[36..40].copy_from_slice(b"TEX0");
    put(&mut bytes, 40, 256);
    put(&mut bytes, 44, 11);
    bytes[128..137].copy_from_slice(b"old-model");
    bytes[256..267].copy_from_slice(b"old-texture");
    bytes
}

fn bbs_arc_fixture(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"ARC\0");
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    bytes.extend_from_slice(&[0; 8]);
    let mut offset = 16 + entries.len() * 32;
    for (name, payload) in entries {
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&(offset as u32).to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&[0; 4]);
        let mut raw = [0_u8; 16];
        raw[..name.len()].copy_from_slice(name.as_bytes());
        bytes.extend_from_slice(&raw);
        offset = (offset + payload.len() + 15) & !15;
    }
    for (_, payload) in entries {
        bytes.extend_from_slice(payload);
        bytes.resize((bytes.len() + 15) & !15, 0);
    }
    bytes
}

fn nested_bar_fixture() -> Vec<u8> {
    let nested = bar_fixture();
    let mut bytes = vec![0; 128 + nested.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&1_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"NEST");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, nested.len() as u32);
    bytes[128..].copy_from_slice(&nested);
    bytes
}

fn treasure_table_fixture() -> Vec<u8> {
    vec![
        3, 0, 2, 0, 2, 0, 91, 1, 0, 4, 9, 3, 52, 18, 7, 0, 7, 0, 8, 0, 1, 8, 2, 1, 33, 0, 9, 0,
    ]
}

fn object_table_fixture() -> Vec<u8> {
    let mut table = vec![0; 112];
    table[..4].copy_from_slice(&3_u32.to_le_bytes());
    table[4..8].copy_from_slice(&1_u32.to_le_bytes());
    table[8..12].copy_from_slice(&1_u32.to_le_bytes());
    table[12] = 4;
    table[16..21].copy_from_slice(b"MODEL");
    table
}

fn selection_table_fixture() -> Vec<u8> {
    let mut table = vec![0; 8 + 64];
    table[..4].copy_from_slice(&2_u32.to_le_bytes());
    table[4..8].copy_from_slice(&1_u32.to_le_bytes());
    table[8..10].copy_from_slice(&1_u16.to_le_bytes());
    table[10] = 1;
    table[11] = 0;
    table[12..14].copy_from_slice(&2_u16.to_le_bytes());
    table[14..16].copy_from_slice(&10_u16.to_le_bytes());
    table
}

fn jigsaw_table_fixture() -> Vec<u8> {
    let mut table = vec![0; 8 + 10];
    table[..4].copy_from_slice(&2_u32.to_le_bytes());
    table[4..8].copy_from_slice(&1_u32.to_le_bytes());
    table[8..18].copy_from_slice(&[1, 1, 100, 0, 2, 3, 4, 5, 6, 0]);
    table
}

fn treasure_bar_fixture() -> Vec<u8> {
    let table = treasure_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"trsr");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn command_table_fixture() -> Vec<u8> {
    let mut table = vec![0; 8 + 48];
    table[..4].copy_from_slice(&2_u32.to_le_bytes());
    table[4..8].copy_from_slice(&1_u32.to_le_bytes());
    table[8..10].copy_from_slice(&1_u16.to_le_bytes());
    table[10..12].copy_from_slice(&2_u16.to_le_bytes());
    table[20..24].copy_from_slice(&0x20_u32.to_le_bytes());
    table[55] = 0xA5;
    table
}

fn command_bar_fixture() -> Vec<u8> {
    let table = command_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"cmd\0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn skeleton_table_fixture() -> Vec<u8> {
    let mut table = Vec::new();
    table.extend_from_slice(&1_u32.to_le_bytes());
    table.extend_from_slice(&1_u32.to_le_bytes());
    table.extend_from_slice(&1_u32.to_le_bytes());
    table.extend_from_slice(&178_u16.to_le_bytes());
    table.extend_from_slice(&86_u16.to_le_bytes());
    table
}

fn skeleton_bar_fixture() -> Vec<u8> {
    let table = skeleton_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"sklt");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn form_level_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 8 + 2 * 8];
    table[..4].copy_from_slice(&2_u32.to_le_bytes());
    table[4..8].copy_from_slice(&2_u32.to_le_bytes());
    table[8] = 0x11;
    table[9] = 0x13;
    table[10..12].copy_from_slice(&100_u16.to_le_bytes());
    table[12..16].copy_from_slice(&200_i32.to_le_bytes());
    table[16] = 0x25;
    table[17] = 0x40;
    table[18..20].copy_from_slice(&300_u16.to_le_bytes());
    table[20..24].copy_from_slice(&400_i32.to_le_bytes());
    table
}

fn form_level_bar_fixture() -> Vec<u8> {
    let table = form_level_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"fmlv");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn level_params_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 99 * 12];
    for level in 0..99 {
        for field in 0..6 {
            table[level * 12 + field * 2..level * 12 + field * 2 + 2]
                .copy_from_slice(&((level * 10 + field) as u16).to_le_bytes());
        }
    }
    table
}

fn level_params_bar_fixture() -> Vec<u8> {
    let table = level_params_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"lvpm");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn level_up_table_fixture() -> Vec<u8> {
    const POINTER_COUNT: usize = 14;
    const LEVEL_COUNT: usize = 99;
    const ENTRY_BYTES: usize = 16;
    const POINTER_TABLE_BYTES: usize = 8 + POINTER_COUNT * 4;
    const BLOCK_BYTES: usize = 4 + LEVEL_COUNT * ENTRY_BYTES;
    let mut table = vec![0_u8; POINTER_TABLE_BYTES + 13 * BLOCK_BYTES];
    table[..4].copy_from_slice(&2_u32.to_le_bytes());
    table[4..8].copy_from_slice(&(POINTER_COUNT as u32).to_le_bytes());
    for pointer_index in 1..POINTER_COUNT {
        let block = POINTER_TABLE_BYTES + (pointer_index - 1) * BLOCK_BYTES;
        table[8 + pointer_index * 4..12 + pointer_index * 4]
            .copy_from_slice(&((block / 4) as u32).to_le_bytes());
        table[block..block + 4].copy_from_slice(&(LEVEL_COUNT as u32).to_le_bytes());
        for record in 0..LEVEL_COUNT {
            let offset = block + 4 + record * ENTRY_BYTES;
            table[offset..offset + 4]
                .copy_from_slice(&((pointer_index * 1000 + record) as i32).to_le_bytes());
            table[offset + 4] = pointer_index as u8;
            table[offset + 5] = record as u8;
            table[offset + 14..offset + 16].copy_from_slice(&0xabcd_u16.to_le_bytes());
        }
    }
    table
}

fn level_up_bar_fixture() -> Vec<u8> {
    let table = level_up_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"lvup");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn bonus_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 40];
    put(&mut table, 0, 2);
    put(&mut table, 4, 2);
    table[8..24].copy_from_slice(&[
        2, 1, 10, 11, 12, 13, 14, 15, 0x34, 0x12, 0x78, 0x56, 1, 2, 3, 4,
    ]);
    table[24..40].copy_from_slice(&[
        2, 2, 20, 21, 22, 23, 24, 25, 0x11, 0x11, 0x22, 0x22, 5, 6, 7, 8,
    ]);
    table
}

fn bonus_bar_fixture() -> Vec<u8> {
    let table = bonus_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"bons");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn prize_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 56];
    put(&mut table, 0, 2);
    put(&mut table, 4, 2);
    table[8..10].copy_from_slice(&1_u16.to_le_bytes());
    table[10..19].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8, 9]);
    table[19] = 0xaa;
    table[20..22].copy_from_slice(&100_u16.to_le_bytes());
    table[22..24].copy_from_slice(&25_i16.to_le_bytes());
    table[24..26].copy_from_slice(&101_u16.to_le_bytes());
    table[26..28].copy_from_slice(&50_i16.to_le_bytes());
    table[28..30].copy_from_slice(&102_u16.to_le_bytes());
    table[30..32].copy_from_slice(&75_i16.to_le_bytes());
    table[32..34].copy_from_slice(&2_u16.to_le_bytes());
    table
}

fn prize_bar_fixture() -> Vec<u8> {
    let table = prize_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"przt");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn battle_level_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 72];
    put(&mut table, 0, 1);
    put(&mut table, 4, 2);
    table[8..12].copy_from_slice(&0_i32.to_le_bytes());
    table[12..16].copy_from_slice(&0x1099_i32.to_le_bytes());
    table[16..35].copy_from_slice(&(1_u8..=19).collect::<Vec<_>>());
    table[35..40].copy_from_slice(&[0xaa, 0xbb, 0xcc, 0xdd, 0xee]);
    table[40..44].copy_from_slice(&1_i32.to_le_bytes());
    table
}

fn battle_level_bar_fixture() -> Vec<u8> {
    let table = battle_level_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"btlv");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn magic_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 120];
    put(&mut table, 0, 1);
    put(&mut table, 4, 2);
    for (offset, world, name, marker) in [
        (8, 0_u8, b"magic/FIRE_1.mag".as_slice(), 0xaa),
        (64, 10_u8, b"magic/FIRE_1x.mag".as_slice(), 0xbb),
    ] {
        table[offset] = 0;
        table[offset + 1] = 1;
        table[offset + 2] = world;
        table[offset + 3] = marker;
        table[offset + 4..offset + 4 + name.len()].copy_from_slice(name);
        table[offset + 36..offset + 38].copy_from_slice(&10_u16.to_le_bytes());
        table[offset + 38..offset + 40].copy_from_slice(&20_u16.to_le_bytes());
        table[offset + 40..offset + 42].copy_from_slice(&(-2_i16).to_le_bytes());
        table[offset + 42..offset + 44].copy_from_slice(&3_i16.to_le_bytes());
        table[offset + 44..offset + 46].copy_from_slice(&4_i16.to_le_bytes());
        table[offset + 46..offset + 48].copy_from_slice(&5_i16.to_le_bytes());
        table[offset + 48..offset + 50].copy_from_slice(&6_i16.to_le_bytes());
        table[offset + 50..offset + 52].copy_from_slice(&7_i16.to_le_bytes());
        table[offset + 52..offset + 55].copy_from_slice(&[8, 9, 10]);
        table[offset + 55] = marker;
    }
    table
}

fn magic_bar_fixture() -> Vec<u8> {
    let table = magic_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"magc");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn limit_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 136];
    put(&mut table, 0, 2);
    put(&mut table, 4, 2);
    for (offset, world, name, marker) in [
        (8, 0_u8, b"limit/SORA.lm".as_slice(), 0xaa),
        (72, 10_u8, b"limit/SORA_W10.lm".as_slice(), 0xbb),
    ] {
        table[offset] = 1;
        table[offset + 1] = 1;
        table[offset + 2] = 0;
        table[offset + 3] = 0;
        table[offset + 4..offset + 4 + name.len()].copy_from_slice(name);
        put(&mut table, offset + 36, 100);
        table[offset + 40..offset + 42].copy_from_slice(&200_u16.to_le_bytes());
        table[offset + 42..offset + 44].copy_from_slice(&300_u16.to_le_bytes());
        table[offset + 44] = world;
        table[offset + 45..offset + 64].fill(marker);
    }
    table
}

fn limit_bar_fixture() -> Vec<u8> {
    let table = limit_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"limt");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn voice_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 36];
    put(&mut table, 0, 1);
    put(&mut table, 4, 2);
    for (offset, character, priority, reserved, first_voice) in
        [(8, 1_u8, 1_u8, 0xaa_u8, -1_i8), (22, 2, 2, 0xbb, 5)]
    {
        table[offset] = character;
        table[offset + 1] = 26;
        table[offset + 2] = priority;
        table[offset + 3] = reserved;
        for index in 0..5 {
            table[offset + 4 + index * 2] = (first_voice + index as i8) as u8;
            table[offset + 5 + index * 2] = (10 + index as i8) as u8;
        }
    }
    table
}

fn voice_bar_fixture() -> Vec<u8> {
    let table = voice_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"vtbl");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn enemy_params_table_fixture() -> Vec<u8> {
    const ENTRY_BYTES: usize = 92;
    let mut table = vec![0_u8; 8 + ENTRY_BYTES * 2];
    put(&mut table, 0, 2);
    put(&mut table, 4, 2);
    for (record_index, id, level, seed) in [(0_usize, 1_u16, 10_u16, 100_u16), (1, 2, 20, 200)] {
        let offset = 8 + record_index * ENTRY_BYTES;
        table[offset..offset + 2].copy_from_slice(&id.to_le_bytes());
        table[offset + 2..offset + 4].copy_from_slice(&level.to_le_bytes());
        for index in 0..32 {
            table[offset + 4 + index * 2..offset + 6 + index * 2]
                .copy_from_slice(&(seed + index as u16).to_le_bytes());
        }
        for (index, field_offset) in (68..ENTRY_BYTES).step_by(2).enumerate() {
            table[offset + field_offset..offset + field_offset + 2]
                .copy_from_slice(&(seed + 100 + index as u16).to_le_bytes());
        }
    }
    table
}

fn enemy_params_bar_fixture() -> Vec<u8> {
    let table = enemy_params_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"enmp");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn attack_params_table_fixture() -> Vec<u8> {
    const ENTRY_BYTES: usize = 48;
    let mut table = vec![0_u8; 8 + ENTRY_BYTES * 2];
    put(&mut table, 0, 6);
    put(&mut table, 4, 2);
    for (record_index, id, sub_id, seed) in [(0_usize, 10_u16, 3_u16, 0x20_u8), (1, 11, 4, 0x60)] {
        let offset = 8 + record_index * ENTRY_BYTES;
        table[offset..offset + 2].copy_from_slice(&sub_id.to_le_bytes());
        table[offset + 2..offset + 4].copy_from_slice(&id.to_le_bytes());
        for (index, byte) in table[offset + 4..offset + ENTRY_BYTES]
            .iter_mut()
            .enumerate()
        {
            *byte = seed.wrapping_add(index as u8);
        }
    }
    table
}

fn attack_params_bar_fixture() -> Vec<u8> {
    let table = attack_params_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"atkp");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn sound_info_table_fixture() -> Vec<u8> {
    const ENTRY_BYTES: usize = 24;
    let mut table = vec![0_u8; 4 + ENTRY_BYTES * 2];
    put(&mut table, 0, 2);
    for record in 0..2 {
        for word in 0..ENTRY_BYTES / 2 {
            let offset = 4 + record * ENTRY_BYTES + word * 2;
            table[offset..offset + 2]
                .copy_from_slice(&(record as u16 * 100 + word as u16).to_le_bytes());
        }
    }
    table
}

fn sound_info_bar_fixture() -> Vec<u8> {
    let table = sound_info_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"zz\0\0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn went_table_fixture() -> Vec<u8> {
    const POINTER_COUNT: usize = 70;
    const SET_COUNT: usize = 24;
    const WORD_BYTES: usize = 4;
    let mut table = vec![0_u8; POINTER_COUNT * WORD_BYTES];
    let mut offsets = Vec::with_capacity(SET_COUNT);
    for set in 0..SET_COUNT {
        let offset = table.len() / WORD_BYTES;
        offsets.push(offset);
        table.extend_from_slice(&2_u32.to_le_bytes());
        table.extend_from_slice(&(1000 + set as u32).to_le_bytes());
    }
    for (slot, offset) in offsets.iter().copied().enumerate() {
        put(&mut table, slot * WORD_BYTES, offset as u32);
    }
    put(&mut table, 69 * WORD_BYTES, offsets[0] as u32);
    table
}

fn went_bar_fixture() -> Vec<u8> {
    let table = went_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"went");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn member_table_fixture() -> Vec<u8> {
    const ENTRY_BYTES: usize = 52;
    const PARTY_BYTES: usize = 28;
    let mut table = vec![0_u8; 8 + ENTRY_BYTES + PARTY_BYTES];
    put(&mut table, 0, 5);
    put(&mut table, 4, 1);
    for (index, byte) in table[8 + ENTRY_BYTES..].iter_mut().enumerate() {
        *byte = (index + 1) as u8;
    }
    table
}

fn member_bar_fixture() -> Vec<u8> {
    let table = member_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"memt");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn area_info_table_fixture() -> Vec<u8> {
    const WORLD_COUNT: usize = 19;
    const HEADER_BYTES: usize = 8 + WORLD_COUNT * 4;
    const ENTRY_BYTES: usize = 64;
    let mut table = vec![0_u8; HEADER_BYTES + 2 * ENTRY_BYTES];
    put(&mut table, 0, 1);
    put(&mut table, 4, WORLD_COUNT as u32);
    let mut offset = HEADER_BYTES;
    for world in 0..WORLD_COUNT {
        let pointer = 8 + world * 4;
        let count = usize::from(world == 1 || world == 2);
        table[pointer..pointer + 2].copy_from_slice(&(count as u16).to_le_bytes());
        table[pointer + 2..pointer + 4].copy_from_slice(&(offset as u16).to_le_bytes());
        if count == 1 {
            put(&mut table, offset, 1);
            put(&mut table, offset + 8, 100 + world as u32);
            offset += ENTRY_BYTES;
        }
    }
    table
}

fn area_info_bar_fixture() -> Vec<u8> {
    let table = area_info_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"arif");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn place_table_fixture() -> Vec<u8> {
    [100_u16.to_le_bytes(), 1_u16.to_le_bytes()].concat()
}

fn place_bar_fixture() -> Vec<u8> {
    let table = place_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"al\0\0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn synthesis_recipe_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 16 + 32];
    put(&mut table, 0, 0x4552_494d);
    put(&mut table, 4, 2);
    put(&mut table, 8, 1);
    table[16..18].copy_from_slice(&7_u16.to_le_bytes());
    table[18] = 1;
    table[19] = 2;
    table[20..22].copy_from_slice(&100_u16.to_le_bytes());
    table
}

fn synthesis_recipe_bar_fixture() -> Vec<u8> {
    let table = synthesis_recipe_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&45_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"reci");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn system_params_table_fixture() -> Vec<u8> {
    let mut table = vec![0_u8; 388];
    put(&mut table, 0, 1);
    put(&mut table, 4, 8);
    for index in 0..95 {
        let offset = 8 + index * 4;
        table[offset..offset + 4].copy_from_slice(&(index as f32 + 0.5).to_le_bytes());
    }
    table
}

fn system_params_bar_fixture() -> Vec<u8> {
    let table = system_params_table_fixture();
    let mut preferences = vec![0_u8; 128 + table.len()];
    preferences[..4].copy_from_slice(b"BAR\x01");
    put(&mut preferences, 4, 1);
    preferences[16..18].copy_from_slice(&2_u16.to_le_bytes());
    preferences[20..24].copy_from_slice(b"sstm");
    put(&mut preferences, 24, 128);
    put(&mut preferences, 28, table.len() as u32);
    preferences[128..].copy_from_slice(&table);

    let mut system = vec![0_u8; 128 + preferences.len()];
    system[..4].copy_from_slice(b"BAR\x01");
    put(&mut system, 4, 1);
    system[16..18].copy_from_slice(&1_u16.to_le_bytes());
    system[20..24].copy_from_slice(b"pref");
    put(&mut system, 24, 128);
    put(&mut system, 28, preferences.len() as u32);
    system[128..].copy_from_slice(&preferences);
    system
}

fn fmab_table_fixture() -> Vec<u8> {
    const COUNT: usize = 2;
    const ENTRY_BYTES: usize = 17 * 4;
    let header = 4 + COUNT * 4;
    let mut table = vec![0_u8; header + COUNT * ENTRY_BYTES];
    put(&mut table, 0, COUNT as u32);
    for index in 0..COUNT {
        let record = header + index * ENTRY_BYTES;
        put(&mut table, 4 + index * 4, record as u32);
        for field in 0..17 {
            let offset = record + field * 4;
            table[offset..offset + 4]
                .copy_from_slice(&((index * 100 + field) as f32 + 0.5).to_le_bytes());
        }
    }
    table
}

fn fmab_bar_fixture() -> Vec<u8> {
    let table = fmab_table_fixture();
    let mut preferences = vec![0_u8; 128 + table.len()];
    preferences[..4].copy_from_slice(b"BAR\x01");
    put(&mut preferences, 4, 1);
    preferences[16..18].copy_from_slice(&2_u16.to_le_bytes());
    preferences[20..24].copy_from_slice(b"fmab");
    put(&mut preferences, 24, 128);
    put(&mut preferences, 28, table.len() as u32);
    preferences[128..].copy_from_slice(&table);

    let mut system = vec![0_u8; 128 + preferences.len()];
    system[..4].copy_from_slice(b"BAR\x01");
    put(&mut system, 4, 1);
    system[16..18].copy_from_slice(&1_u16.to_le_bytes());
    system[20..24].copy_from_slice(b"pref");
    put(&mut system, 24, 128);
    put(&mut system, 28, preferences.len() as u32);
    system[128..].copy_from_slice(&preferences);
    system
}

fn party_params_table_fixture() -> Vec<u8> {
    const POINTER_COUNT: usize = 70;
    const HEADER_BYTES: usize = 4 + POINTER_COUNT * 4;
    const ENTRY_BYTES: usize = 13 * 4;
    let mut table = vec![0_u8; HEADER_BYTES + ENTRY_BYTES];
    put(&mut table, 0, POINTER_COUNT as u32);
    for slot in 1..=34 {
        put(&mut table, 4 + slot * 4, HEADER_BYTES as u32);
    }
    for field in 0..13 {
        let offset = HEADER_BYTES + field * 4;
        table[offset..offset + 4].copy_from_slice(&(field as f32 + 0.5).to_le_bytes());
    }
    table
}

fn party_params_bar_fixture() -> Vec<u8> {
    let table = party_params_table_fixture();
    let mut preferences = vec![0_u8; 128 + table.len()];
    preferences[..4].copy_from_slice(b"BAR\x01");
    put(&mut preferences, 4, 1);
    preferences[16..18].copy_from_slice(&2_u16.to_le_bytes());
    preferences[20..24].copy_from_slice(b"prty");
    put(&mut preferences, 24, 128);
    put(&mut preferences, 28, table.len() as u32);
    preferences[128..].copy_from_slice(&table);

    let mut system = vec![0_u8; 128 + preferences.len()];
    system[..4].copy_from_slice(b"BAR\x01");
    put(&mut system, 4, 1);
    system[16..18].copy_from_slice(&1_u16.to_le_bytes());
    system[20..24].copy_from_slice(b"pref");
    put(&mut system, 24, 128);
    put(&mut system, 28, preferences.len() as u32);
    system[128..].copy_from_slice(&preferences);
    system
}

fn player_params_table_fixture() -> Vec<u8> {
    const ENTRY_BYTES: usize = 128;
    let mut table = vec![0_u8; 8 + 2 * ENTRY_BYTES];
    put(&mut table, 0, 1);
    put(&mut table, 4, 2);
    for (index, (character, id, marker)) in [(1_u8, 7_u16, 0x11_u8), (2, 8, 0x22)]
        .into_iter()
        .enumerate()
    {
        let offset = 8 + index * ENTRY_BYTES;
        table[offset..offset + 2].copy_from_slice(&id.to_le_bytes());
        table[offset + 2] = character;
        table[offset + 3..offset + ENTRY_BYTES].fill(marker);
        for item in 0..32 {
            let at = offset + 12 + item * 2;
            table[at..at + 2].copy_from_slice(&(100 + item as u16).to_le_bytes());
        }
    }
    table
}

fn player_params_bar_fixture() -> Vec<u8> {
    let table = player_params_table_fixture();
    let mut battle = vec![0_u8; 128 + table.len()];
    battle[..4].copy_from_slice(b"BAR\x01");
    put(&mut battle, 4, 1);
    battle[16..18].copy_from_slice(&2_u16.to_le_bytes());
    battle[20..24].copy_from_slice(b"plrp");
    put(&mut battle, 24, 128);
    put(&mut battle, 28, table.len() as u32);
    battle[128..].copy_from_slice(&table);
    battle
}

fn local_set_table_fixture() -> Vec<u8> {
    vec![1, 0, 0, 0, 2, 0, 0, 0, 0x33, 0, 9, 0, 0x40, 0, 0x10, 0]
}

fn local_set_bar_fixture() -> Vec<u8> {
    let table = local_set_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 5);
    let record = 16 + 4 * 16;
    bytes[record..record + 2].copy_from_slice(&2_u16.to_le_bytes());
    bytes[record + 4..record + 8].copy_from_slice(b"locs");
    put(&mut bytes, record + 8, 128);
    put(&mut bytes, record + 12, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn item_table_fixture() -> Vec<u8> {
    let mut table = Vec::new();
    table.extend_from_slice(&6_u32.to_le_bytes());
    table.extend_from_slice(&1_u32.to_le_bytes());
    let mut item = [0_u8; 24];
    item[..2].copy_from_slice(&1_u16.to_le_bytes());
    item[2] = 2;
    item[8..10].copy_from_slice(&10_u16.to_le_bytes());
    table.extend_from_slice(&item);
    table.extend_from_slice(&0_u32.to_le_bytes());
    table.extend_from_slice(&1_u32.to_le_bytes());
    let mut stat = [0_u8; 16];
    stat[..2].copy_from_slice(&7_u16.to_le_bytes());
    stat[4] = 2;
    table.extend_from_slice(&stat);
    table
}

fn item_bar_fixture() -> Vec<u8> {
    let table = item_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"item");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn shop_table_fixture() -> Vec<u8> {
    let mut table = Vec::new();
    table.extend_from_slice(b"TZSH");
    table.extend_from_slice(&7_u16.to_le_bytes());
    table.extend_from_slice(&1_u16.to_le_bytes());
    table.extend_from_slice(&1_u16.to_le_bytes());
    table.extend_from_slice(&1_u16.to_le_bytes());
    table.extend_from_slice(&52_u32.to_le_bytes());
    let mut shop = [0_u8; 24];
    shop[16..18].copy_from_slice(&1_u16.to_le_bytes());
    shop[18] = 3;
    table.extend_from_slice(&shop);
    let mut inventory = [0_u8; 8];
    inventory[..2].copy_from_slice(&u16::MAX.to_le_bytes());
    inventory[2..4].copy_from_slice(&1_u16.to_le_bytes());
    table.extend_from_slice(&inventory);
    table.extend_from_slice(&10_u16.to_le_bytes());
    table.extend_from_slice(&[0, 0]);
    table.extend_from_slice(&10_u16.to_le_bytes());
    table
}

fn shop_bar_fixture() -> Vec<u8> {
    let table = shop_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"shop");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn libretto_table_fixture() -> Vec<u8> {
    let mut table = Vec::new();
    table.extend_from_slice(&3_u32.to_le_bytes());
    table.extend_from_slice(&1_u32.to_le_bytes());
    table.extend_from_slice(&10_u16.to_le_bytes());
    table.extend_from_slice(&2_u16.to_le_bytes());
    table.extend_from_slice(&16_u32.to_le_bytes());
    table.extend_from_slice(&0_u32.to_le_bytes());
    table
}

fn libretto_bar_fixture() -> Vec<u8> {
    let table = libretto_table_fixture();
    let mut bytes = vec![0; 128 + table.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"hb\0\0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, table.len() as u32);
    bytes[128..].copy_from_slice(&table);
    bytes
}

fn message_list_fixture() -> Vec<u8> {
    vec![1, 0, 0, 0, 1, 0, 0, 0, 0x10, 0, 0, 0, 16, 0, 0, 0, 0x2e, 0]
}

fn message_bar_fixture() -> Vec<u8> {
    let messages = message_list_fixture();
    let mut bytes = vec![0; 128 + messages.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&2_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"sys\0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, messages.len() as u32);
    bytes[128..].copy_from_slice(&messages);
    bytes
}

fn spawnpoint_bar_fixture() -> Vec<u8> {
    let original_spawn = [2, 0, 0, 0, 0, 0, 0, 0];
    let mut bytes = vec![0; 128 + original_spawn.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&12_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"b_40");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, original_spawn.len() as u32);
    bytes[128..].copy_from_slice(&original_spawn);
    bytes
}

fn area_script_bar_fixture() -> Vec<u8> {
    let original_script = [
        1, 0, 8, 0, 0xaa, 0xbb, 0xcc, 0xdd, 2, 0, 4, 0, 0xff, 0xff, 0, 0,
    ];
    let mut bytes = vec![0; 128 + original_script.len()];
    bytes[..4].copy_from_slice(b"BAR\x01");
    put(&mut bytes, 4, 1);
    bytes[16..18].copy_from_slice(&13_u16.to_le_bytes());
    bytes[20..24].copy_from_slice(b"evt\0");
    put(&mut bytes, 24, 128);
    put(&mut bytes, 28, original_script.len() as u32);
    bytes[128..].copy_from_slice(&original_script);
    bytes
}

fn plaintext_bar_pair(base: &str) -> (Vec<u8>, Vec<u8>) {
    plaintext_pair_with_bar(base, &bar_fixture())
}

fn plaintext_pair_with_bar(base: &str, bar: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let padded_base = (bar.len() + 15) & !15;
    let total = 64 + padded_base + 32;
    let mut pkg = vec![0; total];
    put(&mut pkg, 0, bar.len() as u32);
    put(&mut pkg, 4, 1);
    put(&mut pkg, 8, u32::MAX - 1);
    put(&mut pkg, 12, 0x91827364);
    pkg[16..25].copy_from_slice(b"voice.bin");
    put(&mut pkg, 48, (64 + bar.len()) as u32);
    put(&mut pkg, 52, 23);
    put(&mut pkg, 56, 20);
    put(&mut pkg, 60, u32::MAX);
    pkg[64..64 + bar.len()].copy_from_slice(bar);
    pkg[64 + padded_base..].fill(0xb2);
    let mut hed = vec![0; 32];
    hed[..16].copy_from_slice(&path_hash(base));
    put(&mut hed, 24, total as u32);
    put(&mut hed, 28, bar.len() as u32);
    (hed, pkg)
}

fn encoded_pair_with_bar(base: &str, bar: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let padded_base = (bar.len() + 15) & !15;
    let mut pkg = vec![0; 16 + padded_base];
    put(&mut pkg, 0, bar.len() as u32);
    put(&mut pkg, 4, 0);
    put(&mut pkg, 8, u32::MAX);
    put(&mut pkg, 12, 0x91827364);
    let mut hed = vec![0; 32];
    hed[..16].copy_from_slice(&path_hash(base));
    put(&mut hed, 24, pkg.len() as u32);
    put(&mut hed, 28, bar.len() as u32);

    // Decoding an all-zero synthetic payload exposes the exact XOR stream for
    // this header. Independent format vectors verify the stream derivation;
    // this helper only builds an adapter-level encoded fixture.
    let index = Index::read(&mut Cursor::new(&hed), pkg.len() as u64).unwrap();
    let bundle = Bundle::read(&mut Cursor::new(&pkg), &index.entries()[0]).unwrap();
    let mut xor_stream = Vec::new();
    bundle
        .copy_decoded_base(&mut Cursor::new(&pkg), &mut xor_stream, &mut |_, _| true)
        .unwrap();
    assert_eq!(xor_stream.len(), bar.len());
    for (encoded, (plain, mask)) in pkg[16..16 + bar.len()]
        .iter_mut()
        .zip(bar.iter().zip(xor_stream))
    {
        *encoded = plain ^ mask;
    }
    (hed, pkg)
}

fn kh1_ard_fixture() -> Vec<u8> {
    let mut bytes = vec![0xCC; 512];
    put(&mut bytes, 0, 32);
    for index in 0..=32 {
        let offset = if index <= 5 {
            160
        } else {
            224 + (index as u32 - 6) * 8
        };
        put(&mut bytes, 4 + index * 4, offset);
    }
    bytes[160..224].fill(0);
    bytes[160..168].copy_from_slice(b"old.mdls");
    bytes[192..200].copy_from_slice(b"old.mset");
    bytes
}

fn test_hex(value: &str) -> Vec<u8> {
    let (pairs, remainder) = value.as_bytes().as_chunks::<2>();
    assert!(remainder.is_empty(), "test vector must contain byte pairs");
    pairs
        .iter()
        .map(|pair| {
            let digit = |byte| match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => panic!("invalid test vector"),
            };
            (digit(pair[0]) << 4) | digit(pair[1])
        })
        .collect()
}

fn encoded_remastered_bar_pair(base: &str) -> (Vec<u8>, Vec<u8>) {
    const ENCODED_BAR: &str = "3F6B8887D2FB4A446ED3833285395CBA1074FDF3D89F382028D55568CB879C840FF53F52E851E16F1F77448527E74C8147E916F35C54E3EBE31E08F94EF2EE48";
    let mut pkg = vec![0; 80];
    put(&mut pkg, 0, 4);
    put(&mut pkg, 4, 1);
    put(&mut pkg, 8, (-2_i32) as u32);
    put(&mut pkg, 12, 0x7856_3412);
    pkg[16..27].copy_from_slice(b"archive.bin");
    put(&mut pkg, 48, 68);
    put(&mut pkg, 52, 0x1122_3344);
    put(&mut pkg, 56, 260);
    put(&mut pkg, 60, 64);
    pkg[64..68].copy_from_slice(b"base");
    pkg[68..80].fill(0xcd);
    pkg.extend(test_hex(ENCODED_BAR));
    let mut hed = vec![0; 32];
    hed[..16].copy_from_slice(&path_hash(base));
    put(&mut hed, 24, pkg.len() as u32);
    put(&mut hed, 28, 4);
    (hed, pkg)
}
fn fake_pe() -> Vec<u8> {
    let mut pe = vec![0; 0x188];
    pe[..2].copy_from_slice(b"MZ");
    put(&mut pe, 0x3c, 0x80);
    pe[0x80..0x84].copy_from_slice(b"PE\0\0");
    pe[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
    pe[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    pe[0x94..0x96].copy_from_slice(&0xf0u16.to_le_bytes());
    pe[0x96..0x98].copy_from_slice(&0x22u16.to_le_bytes());
    pe[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
    pe
}
struct Fixture {
    temp: TempDir,
    game: PathBuf,
    stage: PathBuf,
    id: InstallationId,
}
impl Fixture {
    fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("game");
        let stage = temp.path().join("stage");
        fs::create_dir_all(game.join("Image/dt")).unwrap();
        fs::create_dir(&stage).unwrap();
        for name in [
            "KINGDOM HEARTS FINAL MIX.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX.exe",
        ] {
            fs::write(game.join(name), fake_pe()).unwrap();
        }
        for (i, name) in KH1_PACKAGES.iter().enumerate() {
            let (h, p) = fixture_pair(&format!("room{i}.ard"));
            fs::write(game.join(format!("Image/dt/{name}.hed")), h).unwrap();
            fs::write(game.join(format!("Image/dt/{name}.pkg")), p).unwrap();
        }
        Self {
            temp,
            game,
            stage,
            id: InstallationId::new(),
        }
    }
    fn adapter(&self) -> Kh1PcAdapter {
        Kh1PcAdapter::open(&self.game, "dt", self.id, &mut |_| true).unwrap()
    }
    fn plan(&self, extra: Option<&str>) -> PatchPlan {
        let mut operations = vec![operation(
            "remastered/room0.ard/voice.bin",
            b"replacement voice",
        )];
        if let Some(path) = extra {
            operations.push(operation(path, b"replacement voice"));
        }
        PatchPlan::new(self.id, operations).unwrap()
    }
    fn assert_original(&self) {
        for (i, name) in KH1_PACKAGES.iter().enumerate() {
            let (h, p) = fixture_pair(&format!("room{i}.ard"));
            assert_eq!(
                fs::read(self.game.join(format!("Image/dt/{name}.hed"))).unwrap(),
                h
            );
            assert_eq!(
                fs::read(self.game.join(format!("Image/dt/{name}.pkg"))).unwrap(),
                p
            );
        }
    }
}
fn operation(path: &str, bytes: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.voice").unwrap(),
        path: VirtualPath::new("content/voice").unwrap(),
        size: bytes.len() as u64,
        digest: Digest::new(Sha256::digest(bytes).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Replace(content),
    }
}

fn partitioned_operation(partition: &str, path: &str, bytes: &[u8]) -> PatchOperation {
    let mut operation = operation(path, bytes);
    operation.target = AssetTarget::PartitionedPath {
        partition: AssetPartition::new(partition).unwrap(),
        path: VirtualPath::new(path).unwrap(),
    };
    operation
}

#[test]
fn optional_missing_target_is_skipped_without_weakening_other_validation() {
    let fixture = Fixture::new();
    let plan = PatchPlan::new_with_optional_targets(
        fixture.id,
        vec![operation("missing/optional.bin", b"unused")],
        vec![0],
    )
    .unwrap();
    fixture
        .adapter()
        .validate_plan(&plan, &mut |_| true)
        .unwrap();

    let required = PatchPlan::new(
        fixture.id,
        vec![operation("missing/required.bin", b"unused")],
    )
    .unwrap();
    assert!(matches!(
        fixture.adapter().validate_plan(&required, &mut |_| true),
        Err(Error::Missing(_))
    ));
}

#[test]
fn missing_direct_files_become_panacea_overlays_but_conditional_targets_are_skipped() {
    let fixture = Fixture::new();
    let required =
        PatchPlan::new(fixture.id, vec![operation("new/path/data.bin", b"overlay")]).unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&required, false, false, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert_eq!(overlays.len(), 1);
    assert_eq!(
        overlays[0].destination,
        ".moogle-panacea/kh1/new/path/data.bin"
    );

    let precedence = PatchPlan::new(
        fixture.id,
        vec![
            operation("new/path/shared.bin", b"low"),
            operation("NEW/path/shared.bin", b"high"),
        ],
    )
    .unwrap();
    let (_, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&precedence, false, false, &mut |_| true)
        .unwrap();
    assert_eq!(overlays.len(), 1);
    let lua_backend::OverlayContent::Direct(content) = &overlays[0].content else {
        panic!("expected direct overlay");
    };
    assert_eq!(content.digest, Digest::new(Sha256::digest(b"high").into()));

    let conditional = PatchPlan::new_with_optional_targets(
        fixture.id,
        vec![operation("new/path/optional.bin", b"unused")],
        vec![0],
    )
    .unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&conditional, false, false, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert!(overlays.is_empty());

    let existing =
        PatchPlan::new(fixture.id, vec![operation("room0.ard", b"replacement")]).unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&existing, false, false, &mut |_| true)
        .unwrap();
    assert_eq!(native.operations(), existing.operations());
    assert!(overlays.is_empty());

    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&existing, true, false, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert_eq!(overlays.len(), 1);
    assert_eq!(overlays[0].destination, ".moogle-panacea/kh1/room0.ard");
}

#[test]
fn explicit_partition_disambiguates_install_and_rolls_back_exactly() {
    let fixture = Fixture::new();
    let first = fixture_pair("shared.bin");
    let second = fixture_pair("shared.bin");
    fs::write(fixture.game.join("Image/dt/kh1_first.hed"), &first.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_first.pkg"), &first.1).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_second.hed"), &second.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_second.pkg"), &second.1).unwrap();

    let ambiguous = PatchPlan::new(
        fixture.id,
        vec![operation("shared.bin", b"partition replacement")],
    )
    .unwrap();
    let (overlay_native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&ambiguous, true, false, &mut |_| true)
        .unwrap();
    assert!(overlay_native.operations().is_empty());
    assert_eq!(overlays.len(), 1);
    assert!(matches!(
        fixture.adapter().validate_plan(&ambiguous, &mut |_| true),
        Err(Error::Missing(_))
    ));
    let optional_ambiguous = PatchPlan::new_with_optional_targets(
        fixture.id,
        vec![operation("shared.bin", b"partition replacement")],
        vec![0],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .validate_plan(&optional_ambiguous, &mut |_| true),
        Err(Error::Missing(_))
    ));

    let unknown = PatchPlan::new(
        fixture.id,
        vec![partitioned_operation(
            "kh1_unknown",
            "shared.bin",
            b"partition replacement",
        )],
    )
    .unwrap();
    assert!(matches!(
        fixture.adapter().validate_plan(&unknown, &mut |_| true),
        Err(Error::Unsupported(_))
    ));

    let plan = PatchPlan::new(
        fixture.id,
        vec![partitioned_operation(
            "kh1_second",
            "shared.bin",
            b"partition replacement",
        )],
    )
    .unwrap();
    let (overlay_native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, true, false, &mut |_| true)
        .unwrap();
    assert!(overlay_native.operations().is_empty());
    assert_eq!(overlays.len(), 1);

    let conflicting = PatchPlan::new(
        fixture.id,
        vec![
            partitioned_operation("kh1_first", "shared.bin", b"first replacement"),
            partitioned_operation("kh1_second", "shared.bin", b"second replacement"),
        ],
    )
    .unwrap();
    let (conflicting_native, conflicting_overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&conflicting, true, false, &mut |_| true)
        .unwrap();
    assert_eq!(conflicting_native.operations(), conflicting.operations());
    assert!(conflicting_overlays.is_empty());

    let prepared = fixture
        .adapter()
        .prepare(
            &plan,
            &Provider(b"partition replacement"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        first.1
    );
    assert_ne!(
        fs::read(fixture.game.join("Image/dt/kh1_second.pkg")).unwrap(),
        second.1
    );
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap(),
        first.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        first.1
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_second.hed")).unwrap(),
        second.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_second.pkg")).unwrap(),
        second.1
    );
}

#[test]
fn shared_theater_package_requires_an_explicit_case_insensitive_partition() {
    let fixture = Fixture::new();
    let original = fixture_pair("shared/movie.bin");
    fs::write(fixture.game.join("Image/dt/Theater.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/Theater.pkg"), &original.1).unwrap();

    let adapter = fixture.adapter();
    assert_eq!(adapter.packages().len(), KH1_PACKAGES.len() + 1);

    let implicit = PatchPlan::new(
        fixture.id,
        vec![operation(
            "remastered/shared/movie.bin/voice.bin",
            b"shared replacement",
        )],
    )
    .unwrap();
    assert!(matches!(
        adapter.validate_plan(&implicit, &mut |_| true),
        Err(Error::Missing(_))
    ));

    let explicit = PatchPlan::new(
        fixture.id,
        vec![partitioned_operation(
            "theater",
            "remastered/shared/movie.bin/voice.bin",
            b"shared replacement",
        )],
    )
    .unwrap();
    adapter.validate_plan(&explicit, &mut |_| true).unwrap();
    let prepared = adapter
        .prepare(
            &explicit,
            &Provider(b"shared replacement"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_ne!(
        fs::read(fixture.game.join("Image/dt/Theater.pkg")).unwrap(),
        original.1
    );
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/Theater.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/Theater.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn incomplete_shared_theater_package_fails_before_opening_the_installation() {
    let fixture = Fixture::new();
    let (hed, _) = fixture_pair("shared/movie.bin");
    fs::write(fixture.game.join("Image/dt/Theater.hed"), hed).unwrap();

    assert!(matches!(
        Kh1PcAdapter::open(&fixture.game, "dt", fixture.id, &mut |_| true),
        Err(Error::Missing(message)) if message.contains("incomplete storage partition Theater")
    ));
}

fn archive_operation(path: &str, selector: ArchiveEntrySelector, bytes: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.archive").unwrap(),
        path: VirtualPath::new("content/archive-entry").unwrap(),
        size: bytes.len() as u64,
        digest: Digest::new(Sha256::digest(bytes).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector,
                action: ArchiveEntryAction::Replace(content),
            }],
        }),
    }
}

fn nested_archive_operation(path: &str, bytes: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.nested-archive").unwrap(),
        path: VirtualPath::new("content/nested-entry").unwrap(),
        size: bytes.len() as u64,
        digest: Digest::new(Sha256::digest(bytes).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Position(0),
                action: ArchiveEntryAction::Transform(Box::new(ArchiveRecipe {
                    format: ArchiveFormat::BarV1,
                    entries: vec![ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Position(1),
                        action: ArchiveEntryAction::Replace(content),
                    }],
                })),
            }],
        }),
    }
}

fn missing_nested_motion_set_operation(path: &str, bytes: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.new-motion-set").unwrap(),
        path: VirtualPath::new("content/idle.anb").unwrap(),
        size: bytes.len() as u64,
        digest: Digest::new(Sha256::digest(bytes).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 20,
                    name: *b"MSET",
                },
                action: ArchiveEntryAction::Transform(Box::new(ArchiveRecipe {
                    format: ArchiveFormat::BarV1Player,
                    entries: vec![ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Named {
                            kind: 9,
                            name: *b"idle",
                        },
                        action: ArchiveEntryAction::Replace(content),
                    }],
                })),
            }],
        }),
    }
}

fn treasure_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    treasure_patch_operation_from(path, "test.treasure-patch", "content/treasures.yml", yaml)
}

fn command_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.command-patch").unwrap(),
        path: VirtualPath::new("content/commands.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"cmd\0",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Command,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn skeleton_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.skeleton-patch").unwrap(),
        path: VirtualPath::new("content/skeleton.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"sklt",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Skeleton,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn form_level_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"fmlv",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2FormLevel,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn level_params_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.level-params-patch").unwrap(),
        path: VirtualPath::new("content/lvpm.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"lvpm",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2LevelParams,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn level_up_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    level_up_patch_operation_from(path, "test.level-up-patch", "content/lvup.yml", yaml)
}

fn level_up_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"lvup",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2LevelUp,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn bonus_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    bonus_patch_operation_from(path, "test.bonus-patch", "content/bons.yml", yaml)
}

fn bonus_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"bons",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Bonus,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn prize_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    prize_patch_operation_from(path, "test.prize-patch", "content/przt.yml", yaml)
}

fn prize_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"przt",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Prize,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn battle_level_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    battle_level_patch_operation_from(path, "test.battle-level-patch", "content/btlv.yml", yaml)
}

fn battle_level_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"btlv",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2BattleLevel,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn magic_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    magic_patch_operation_from(path, "test.magic-patch", "content/magc.yml", yaml)
}

fn magic_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"magc",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Magic,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn limit_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    limit_patch_operation_from(path, "test.limit-patch", "content/limt.yml", yaml)
}

fn limit_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"limt",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Limit,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn voice_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    voice_patch_operation_from(path, "test.voice-patch", "content/vtbl.yml", yaml)
}

fn voice_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"vtbl",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Voice,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn enemy_params_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    enemy_params_patch_operation_from(path, "test.enemy-params", "content/enmp.yml", yaml)
}

fn enemy_params_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"enmp",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2EnemyParams,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn attack_params_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    attack_params_patch_operation_from(path, "test.attack-params", "content/atkp.yml", yaml)
}

fn attack_params_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"atkp",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2AttackParams,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn sound_info_patch_operation_from(package: &str, source: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("12soundinfo.bar").unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"zz\0\0",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2SoundInfo,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn went_patch_operation_from(package: &str, source: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("03system.bin").unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"went",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Went,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn member_patch_operation_from(package: &str, source: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("03system.bin").unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"memt",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Member,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn area_info_patch_operation_from(package: &str, source: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("03system.bin").unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"arif",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2AreaInfo,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn place_patch_operation_from(
    target: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(target).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"al\0\0",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Place,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn synthesis_recipe_patch_operation(yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.synthesis-recipe").unwrap(),
        path: VirtualPath::new("content/recipe.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("mixdata.bar").unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 45,
                    name: *b"reci",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2SynthesisRecipe,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn root_synthesis_recipe_patch_operation(yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.root-synthesis-recipe").unwrap(),
        path: VirtualPath::new("content/recipe.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("synthesis.bin").unwrap()),
        action: PatchAction::ListPatch {
            kind: ListPatchKind::Kh2SynthesisRecipe,
            patches: vec![content],
        },
    }
}

fn system_params_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    system_params_patch_operation_from(path, "test.system-params", "content/sstm.yml", yaml)
}

fn system_params_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 1,
                    name: *b"pref",
                },
                action: ArchiveEntryAction::Transform(Box::new(ArchiveRecipe {
                    format: ArchiveFormat::BarV1,
                    entries: vec![ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Named {
                            kind: 2,
                            name: *b"sstm",
                        },
                        action: ArchiveEntryAction::ListPatch {
                            kind: ListPatchKind::Kh2SystemParams,
                            patches: vec![content],
                        },
                    }],
                })),
            }],
        }),
    }
}

fn fmab_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    fmab_patch_operation_from(path, "test.fmab", "content/fmab.yml", yaml)
}

fn fmab_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 1,
                    name: *b"pref",
                },
                action: ArchiveEntryAction::Transform(Box::new(ArchiveRecipe {
                    format: ArchiveFormat::BarV1,
                    entries: vec![ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Named {
                            kind: 2,
                            name: *b"fmab",
                        },
                        action: ArchiveEntryAction::ListPatch {
                            kind: ListPatchKind::Kh2Fmab,
                            patches: vec![content],
                        },
                    }],
                })),
            }],
        }),
    }
}

fn party_params_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    party_params_patch_operation_from(path, "test.party-params", "content/prty.yml", yaml)
}

fn party_params_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 1,
                    name: *b"pref",
                },
                action: ArchiveEntryAction::Transform(Box::new(ArchiveRecipe {
                    format: ArchiveFormat::BarV1,
                    entries: vec![ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Named {
                            kind: 2,
                            name: *b"prty",
                        },
                        action: ArchiveEntryAction::ListPatch {
                            kind: ListPatchKind::Kh2PartyParams,
                            patches: vec![content],
                        },
                    }],
                })),
            }],
        }),
    }
}

fn player_params_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.player-params").unwrap(),
        path: VirtualPath::new("content/plrp.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"plrp",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2PlayerParams,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn read_root_table(fixture: &Kh2Fixture, name: [u8; 4]) -> Vec<u8> {
    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named { kind: 2, name },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap()
}

fn read_nested_system_table(fixture: &Kh2Fixture, name: [u8; 4]) -> Vec<u8> {
    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let preferences = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 1,
            name: *b"pref",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let preferences_len = preferences.len() as u64;
    read_entry_bounded(
        &mut Cursor::new(preferences),
        preferences_len,
        BarSelector::Named { kind: 2, name },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap()
}

fn treasure_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"trsr",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Treasure,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn object_patch_operation_from(package: &str, source: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("00objentry.bin").unwrap()),
        action: PatchAction::ListPatch {
            kind: ListPatchKind::Kh2ObjectEntry,
            patches: vec![content],
        },
    }
}

fn ard_resource_patch_operation(package: &str, sources: &[(&str, &[u8])]) -> PatchOperation {
    let package = ModId::new(package).unwrap();
    let patches = sources
        .iter()
        .map(|(path, bytes)| ContentRef {
            package: package.clone(),
            path: VirtualPath::new(*path).unwrap(),
            size: bytes.len() as u64,
            digest: Digest::new(Sha256::digest(bytes).into()),
        })
        .collect();
    PatchOperation {
        source_mod: package,
        target: AssetTarget::Path(VirtualPath::new("room0.ard").unwrap()),
        action: PatchAction::ListPatch {
            kind: ListPatchKind::Kh1ArdResource,
            patches,
        },
    }
}

fn selection_patch_operation_from(package: &str, source: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("14mission.bin").unwrap()),
        action: PatchAction::ListPatch {
            kind: ListPatchKind::Kh2Selection,
            patches: vec![content],
        },
    }
}

fn jigsaw_patch_operation_from(package: &str, source: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("15jigsaw.bin").unwrap()),
        action: PatchAction::ListPatch {
            kind: ListPatchKind::Kh2Jigsaw,
            patches: vec![content],
        },
    }
}

fn local_set_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.local-set-patch").unwrap(),
        path: VirtualPath::new("content/localset.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Position(4),
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2LocalSet,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn item_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.item-patch").unwrap(),
        path: VirtualPath::new("content/items.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"item",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Item,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn shop_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.shop-patch").unwrap(),
        path: VirtualPath::new("content/shop.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"shop",
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Shop,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn libretto_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.libretto-patch").unwrap(),
        path: VirtualPath::new("content/libretto.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: [b'h', b'b', 0, 0],
                },
                action: ArchiveEntryAction::ListPatch {
                    kind: ListPatchKind::Kh2Libretto,
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn message_patch_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    message_patch_operation_with_language(path, yaml, MessageLanguage::English)
}

fn message_patch_operation_with_language(
    path: &str,
    yaml: &[u8],
    language: MessageLanguage,
) -> PatchOperation {
    let mut operation =
        message_patch_operation_from(path, "test.message-patch", "content/messages.yml", yaml);
    let PatchAction::Transform(recipe) = &mut operation.action else {
        unreachable!("message patch helper always creates an archive recipe");
    };
    let ArchiveEntryAction::MessagePatch { kind, .. } = &mut recipe.entries[0].action else {
        unreachable!("message patch helper always creates a message action");
    };
    *kind = MessagePatchKind::Kh2System { language };
    operation
}

fn message_patch_operation_from(
    path: &str,
    package: &str,
    source: &str,
    yaml: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 2,
                    name: *b"sys\0",
                },
                action: ArchiveEntryAction::MessagePatch {
                    kind: MessagePatchKind::Kh2System {
                        language: MessageLanguage::English,
                    },
                    patches: vec![content],
                },
            }],
        }),
    }
}

fn spawnpoint_operation(path: &str, yaml: &[u8]) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new("test.spawnpoint").unwrap(),
        path: VirtualPath::new("content/spawnpoint.yml").unwrap(),
        size: yaml.len() as u64,
        digest: Digest::new(Sha256::digest(yaml).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 12,
                    name: *b"b_40",
                },
                action: ArchiveEntryAction::SpawnPoint { source: content },
            }],
        }),
    }
}

fn area_script_operation(path: &str, script: &[u8]) -> PatchOperation {
    area_script_operation_from(path, "test.area-script", "content/area-script.asm", script)
}

fn area_script_operation_from(
    path: &str,
    package: &str,
    source: &str,
    script: &[u8],
) -> PatchOperation {
    let content = ContentRef {
        package: ModId::new(package).unwrap(),
        path: VirtualPath::new(source).unwrap(),
        size: script.len() as u64,
        digest: Digest::new(Sha256::digest(script).into()),
    };
    PatchOperation {
        source_mod: content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new(path).unwrap()),
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 13,
                    name: *b"evt\0",
                },
                action: ArchiveEntryAction::AreaDataScript {
                    sources: vec![content],
                },
            }],
        }),
    }
}
struct Provider(&'static [u8]);
impl ContentProvider for Provider {
    fn copy_to(
        &self,
        _: &ContentRef,
        writer: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        writer.write_all(self.0)?;
        Ok(())
    }
}

struct PathProvider(&'static [(&'static str, &'static [u8])]);
impl ContentProvider for PathProvider {
    fn copy_to(
        &self,
        content: &ContentRef,
        writer: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        let bytes = self
            .0
            .iter()
            .find_map(|(path, bytes)| (content.path.as_str() == *path).then_some(*bytes))
            .expect("test content must be registered");
        writer.write_all(bytes)?;
        Ok(())
    }
}

struct OwnedProvider(Vec<u8>);
impl ContentProvider for OwnedProvider {
    fn copy_to(
        &self,
        _: &ContentRef,
        writer: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        writer.write_all(&self.0)?;
        Ok(())
    }
}

struct MapProvider(Vec<(String, Vec<u8>)>);
impl ContentProvider for MapProvider {
    fn copy_to(
        &self,
        content: &ContentRef,
        writer: &mut dyn Write,
    ) -> std::result::Result<(), AdapterError> {
        let bytes = self
            .0
            .iter()
            .find_map(|(path, bytes)| (content.path.as_str() == path).then_some(bytes))
            .expect("test content must be registered");
        writer.write_all(bytes)?;
        Ok(())
    }
}

fn synthetic_imgd(pixel: [u8; 4]) -> Vec<u8> {
    let mut image = vec![0_u8; 0x40 + pixel.len()];
    image[..4].copy_from_slice(b"IMGD");
    put(&mut image, 4, 0x100);
    put(&mut image, 8, 0x40);
    put(&mut image, 12, pixel.len() as u32);
    put(&mut image, 16, 0x44);
    image[0x1c..0x1e].copy_from_slice(&1_u16.to_le_bytes());
    image[0x1e..0x20].copy_from_slice(&1_u16.to_le_bytes());
    image[0x40..].copy_from_slice(&pixel);
    moogle_formats_kh2_image::validate_imgd(&image).unwrap();
    image
}

fn synthetic_imgz(images: &[Vec<u8>]) -> Vec<u8> {
    let directory_end = 0x10 + images.len() * 8;
    let data_start = directory_end.next_multiple_of(0x10);
    let mut output = vec![0_u8; data_start];
    output[..4].copy_from_slice(b"IMGZ");
    put(&mut output, 4, 0x100);
    put(&mut output, 8, 0x10);
    put(&mut output, 12, images.len() as u32);
    for (index, image) in images.iter().enumerate() {
        let offset = output.len();
        put(&mut output, 0x10 + index * 8, offset as u32);
        put(&mut output, 0x14 + index * 8, image.len() as u32);
        output.extend_from_slice(image);
    }
    output
}

#[test]
fn imgz_recipe_replaces_an_index_and_preserves_other_images() {
    let temporary = tempfile::tempdir().unwrap();
    let first = synthetic_imgd([1, 2, 3, 255]);
    let second = synthetic_imgd([4, 5, 6, 255]);
    let replacement = synthetic_imgd([7, 8, 9, 255]);
    let input_path = temporary.path().join("input.imgz");
    fs::write(&input_path, synthetic_imgz(&[first.clone(), second])).unwrap();
    let source = ContentRef {
        package: ModId::new("example.imgz").unwrap(),
        path: VirtualPath::new("content/replacement.imd").unwrap(),
        size: replacement.len() as u64,
        digest: Digest::new(Sha256::digest(&replacement).into()),
    };
    let recipe = ArchiveRecipe {
        format: ArchiveFormat::Imgz,
        entries: vec![ArchiveEntryRecipe {
            selector: ArchiveEntrySelector::Position(1),
            action: ArchiveEntryAction::Replace(source),
        }],
    };
    let mut sequence = 0;
    let output_path = rebuild_archive_recipe_file(
        None,
        &input_path,
        &recipe,
        &OwnedProvider(replacement.clone()),
        temporary.path(),
        &mut sequence,
        &mut |_| true,
    )
    .unwrap();
    let output = fs::read(output_path).unwrap();
    assert_eq!(u32::from_le_bytes(output[12..16].try_into().unwrap()), 2);
    let first_offset = u32::from_le_bytes(output[16..20].try_into().unwrap()) as usize;
    let first_size = u32::from_le_bytes(output[20..24].try_into().unwrap()) as usize;
    let second_offset = u32::from_le_bytes(output[24..28].try_into().unwrap()) as usize;
    let second_size = u32::from_le_bytes(output[28..32].try_into().unwrap()) as usize;
    assert_eq!(&output[first_offset..first_offset + first_size], first);
    assert_eq!(
        &output[second_offset..second_offset + second_size],
        replacement
    );
}

#[test]
fn imgz_recipe_is_kh2_only_and_cancellation_leaves_no_output() {
    let temporary = tempfile::tempdir().unwrap();
    let image = synthetic_imgd([1, 2, 3, 255]);
    let input_path = temporary.path().join("input.imgz");
    fs::write(&input_path, synthetic_imgz(std::slice::from_ref(&image))).unwrap();
    let source = ContentRef {
        package: ModId::new("example.imgz-cancel").unwrap(),
        path: VirtualPath::new("content/replacement.imd").unwrap(),
        size: image.len() as u64,
        digest: Digest::new(Sha256::digest(&image).into()),
    };
    let recipe = ArchiveRecipe {
        format: ArchiveFormat::Imgz,
        entries: vec![ArchiveEntryRecipe {
            selector: ArchiveEntrySelector::Position(0),
            action: ArchiveEntryAction::Replace(source),
        }],
    };
    assert!(validate_archive_recipe(&recipe, "image/example.imz", KH2_GAME).is_ok());
    assert!(validate_archive_recipe(&recipe, "image/example.imz", GAME).is_err());

    let mut sequence = 0;
    assert!(matches!(
        rebuild_archive_recipe_file(
            None,
            &input_path,
            &recipe,
            &OwnedProvider(image),
            temporary.path(),
            &mut sequence,
            &mut |_| false,
        ),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(temporary.path()).unwrap().count(), 1);
}

#[test]
fn archive_recipe_is_staged_installed_verified_and_rolled_back() {
    let f = Fixture::new();
    let mut input_bar = bar_fixture();
    put(&mut input_bar, 12, 1);
    let original = plaintext_pair_with_bar("room0.ard", &input_bar);
    fs::write(f.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(f.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        f.id,
        vec![archive_operation(
            "room0.ard",
            ArchiveEntrySelector::Position(1),
            b"new-two",
        )],
    )
    .unwrap();
    let prepared = f
        .adapter()
        .prepare(&plan, &Provider(b"new-two"), &f.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(f.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut pkg = File::open(f.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let directory = read_directory(&mut Cursor::new(&rebuilt), rebuilt.len() as u64).unwrap();
    assert_eq!(
        directory.motionset,
        moogle_formats_bar::MotionsetType::Player
    );
    for (selector, expected) in [
        (BarSelector::Position(0), b"old1".as_slice()),
        (BarSelector::Position(1), b"new-two".as_slice()),
    ] {
        let entry = &directory.entries[directory.select(selector).unwrap()];
        let start = entry.offset as usize;
        assert_eq!(&rebuilt[start..start + entry.size as usize], expected);
    }
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&f.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh1_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn original_asset_copy_is_staged_installed_and_rolled_back() {
    let fixture = Fixture::new();
    let source_pkg = fixture
        .game
        .join(format!("Image/dt/{}.pkg", KH1_PACKAGES[1]));
    let mut source_bytes = fs::read(&source_pkg).unwrap();
    source_bytes[80..112].fill(0xc3);
    fs::write(&source_pkg, &source_bytes).unwrap();
    let destination_hed = fixture.game.join("Image/dt/kh1_first.hed");
    let destination_pkg = fixture.game.join("Image/dt/kh1_first.pkg");
    let original_hed = fs::read(&destination_hed).unwrap();
    let original_pkg = fs::read(&destination_pkg).unwrap();
    let source = AssetTarget::Path(VirtualPath::new("remastered/room1.ard/voice.bin").unwrap());
    let adapter = fixture.adapter();
    let expected = adapter.read_original_asset(&source, &mut |_| true).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![PatchOperation {
            source_mod: ModId::new("test.original-copy").unwrap(),
            target: AssetTarget::Path(VirtualPath::new("remastered/room0.ard/voice.bin").unwrap()),
            action: PatchAction::CopyOriginal(source),
        }],
    )
    .unwrap();
    let prepared = adapter
        .prepare(&plan, &Provider(b""), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(fs::read(&destination_pkg).unwrap(), original_pkg);
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(prepared);

    let installed = fixture
        .adapter()
        .read_original_asset(
            &AssetTarget::Path(VirtualPath::new("remastered/room0.ard/voice.bin").unwrap()),
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(installed, expected);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(fs::read(destination_hed).unwrap(), original_hed);
    assert_eq!(fs::read(destination_pkg).unwrap(), original_pkg);
    assert_eq!(fs::read(source_pkg).unwrap(), source_bytes);
}

#[test]
fn missing_original_asset_fails_before_staging_or_game_writes() {
    let fixture = Fixture::new();
    let plan = PatchPlan::new(
        fixture.id,
        vec![PatchOperation {
            source_mod: ModId::new("test.missing-original-copy").unwrap(),
            target: AssetTarget::Path(VirtualPath::new("remastered/room0.ard/voice.bin").unwrap()),
            action: PatchAction::CopyOriginal(AssetTarget::Path(
                VirtualPath::new("missing/original.bin").unwrap(),
            )),
        }],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(b""), &fixture.stage, &mut |_| true),
        Err(Error::Missing(_))
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    fixture.assert_original();
}

#[test]
fn model_and_texture_copies_are_installed_verified_and_rolled_back() {
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &model_texture_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();

    let package = ModId::new("test.model-texture").unwrap();
    let content = |path: &str, bytes: &[u8]| ContentRef {
        package: package.clone(),
        path: VirtualPath::new(path).unwrap(),
        size: bytes.len() as u64,
        digest: Digest::new(Sha256::digest(bytes).into()),
    };
    let model = content("content/model", b"new-model");
    let texture = content("content/texture", b"new-texture");
    let plan = PatchPlan::new(
        fixture.id,
        vec![PatchOperation {
            source_mod: package,
            target: AssetTarget::Path(VirtualPath::new("kh2_room0.ard").unwrap()),
            action: PatchAction::Transform(ArchiveRecipe {
                format: ArchiveFormat::BarV1,
                entries: vec![
                    ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Named {
                            kind: 4,
                            name: *b"MDL0",
                        },
                        action: ArchiveEntryAction::Replace(model),
                    },
                    ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Named {
                            kind: 7,
                            name: *b"TEX0",
                        },
                        action: ArchiveEntryAction::Replace(texture),
                    },
                ],
            }),
        }],
    )
    .unwrap();
    let provider = MapProvider(vec![
        ("content/model".into(), b"new-model".to_vec()),
        ("content/texture".into(), b"new-texture".to_vec()),
    ]);
    let prepared = fixture
        .adapter()
        .prepare(&plan, &provider, &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    for (kind, name, expected) in [
        (4, *b"MDL0", b"new-model".as_slice()),
        (7, *b"TEX0", b"new-texture".as_slice()),
    ] {
        assert_eq!(
            read_entry_bounded(
                &mut Cursor::new(&rebuilt),
                rebuilt.len() as u64,
                BarSelector::Named { kind, name },
                64,
                &|| false,
            )
            .unwrap(),
            expected
        );
    }
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn nested_archive_recipe_is_installed_verified_and_rolled_back() {
    let fixture = Fixture::new();
    let original = plaintext_pair_with_bar("room0.ard", &nested_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![nested_archive_operation("room0.ard", b"nested-new")],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(b"nested-new"), &fixture.stage, &mut |_| {
            true
        })
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut outer = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut outer, &mut |_, _| true)
        .unwrap();
    let nested = read_entry_bounded(
        &mut Cursor::new(&outer),
        outer.len() as u64,
        BarSelector::Position(0),
        MAX_NESTED_ARCHIVE_BYTES,
        &|| false,
    )
    .unwrap();
    for (selector, expected) in [
        (BarSelector::Position(0), b"old1".as_slice()),
        (BarSelector::Position(1), b"nested-new".as_slice()),
    ] {
        let bytes = read_entry_bounded(
            &mut Cursor::new(&nested),
            nested.len() as u64,
            selector,
            64,
            &|| false,
        )
        .unwrap();
        assert_eq!(bytes, expected);
    }
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn missing_nested_motion_set_bar_is_created_installed_and_rolled_back() {
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![missing_nested_motion_set_operation(
            "kh2_room0.ard",
            b"new animation",
        )],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(
            &plan,
            &Provider(b"new animation"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut outer = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut outer, &mut |_, _| true)
        .unwrap();
    let nested = read_entry_bounded(
        &mut Cursor::new(&outer),
        outer.len() as u64,
        BarSelector::Named {
            kind: 20,
            name: *b"MSET",
        },
        MAX_NESTED_ARCHIVE_BYTES,
        &|| false,
    )
    .unwrap();
    let directory = read_directory(&mut Cursor::new(&nested), nested.len() as u64).unwrap();
    assert_eq!(
        directory.motionset,
        moogle_formats_bar::MotionsetType::Player
    );
    assert_eq!(
        read_entry_bounded(
            &mut Cursor::new(&nested),
            nested.len() as u64,
            BarSelector::Named {
                kind: 9,
                name: *b"idle",
            },
            64,
            &|| false,
        )
        .unwrap(),
        b"new animation"
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn cancelling_missing_nested_bar_creation_does_not_modify_the_installation() {
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![missing_nested_motion_set_operation(
            "kh2_room0.ard",
            b"new animation",
        )],
    )
    .unwrap();
    let result = fixture.adapter().prepare(
        &plan,
        &Provider(b"new animation"),
        &fixture.stage,
        &mut |event| event.phase != "creating-nested-archive",
    );
    assert!(matches!(result, Err(Error::Archive(BarError::Cancelled))));
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn cancelling_nested_archive_preparation_does_not_modify_the_installation() {
    let fixture = Fixture::new();
    let original = plaintext_pair_with_bar("room0.ard", &nested_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![nested_archive_operation("room0.ard", b"nested-new")],
    )
    .unwrap();
    let result = fixture.adapter().prepare(
        &plan,
        &Provider(b"nested-new"),
        &fixture.stage,
        &mut |event| event.phase != "reading-nested-archive",
    );
    assert!(matches!(result, Err(Error::Archive(_))));
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn archive_recipe_depth_is_rejected_before_staging() {
    let fixture = Fixture::new();
    let bytes = b"replacement";
    let content = ContentRef {
        package: ModId::new("test.deep-archive").unwrap(),
        path: VirtualPath::new("content/replacement").unwrap(),
        size: bytes.len() as u64,
        digest: Digest::new(Sha256::digest(bytes).into()),
    };
    let mut recipe = ArchiveRecipe {
        format: ArchiveFormat::BarV1,
        entries: vec![ArchiveEntryRecipe {
            selector: ArchiveEntrySelector::Position(0),
            action: ArchiveEntryAction::Replace(content.clone()),
        }],
    };
    for _ in 0..MAX_ARCHIVE_RECIPE_DEPTH {
        recipe = ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Position(0),
                action: ArchiveEntryAction::Transform(Box::new(recipe)),
            }],
        };
    }
    let plan = PatchPlan::new(
        fixture.id,
        vec![PatchOperation {
            source_mod: content.package,
            target: AssetTarget::Path(VirtualPath::new("room0.ard").unwrap()),
            action: PatchAction::Transform(recipe),
        }],
    )
    .unwrap();
    assert!(matches!(
        fixture.adapter().validate_plan(&plan, &mut |_| true),
        Err(Error::Unsupported(_))
    ));
}

#[test]
fn encoded_remastered_archive_is_decoded_rebuilt_and_rolled_back() {
    let fixture = Fixture::new();
    let original = encoded_remastered_bar_pair("room0.ard");
    fs::write(fixture.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![archive_operation(
            "remastered/room0.ard/archive.bin",
            ArchiveEntrySelector::Position(1),
            b"new-two",
        )],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(b"new-two"), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    assert_eq!(bundle.sections[0].storage_code, -2);
    let mut rebuilt = Vec::new();
    bundle
        .copy_decoded_section(&mut pkg, "archive.bin", &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let directory = read_directory(&mut Cursor::new(&rebuilt), rebuilt.len() as u64).unwrap();
    for (selector, expected) in [
        (BarSelector::Position(0), b"old1".as_slice()),
        (BarSelector::Position(1), b"new-two".as_slice()),
    ] {
        let entry = &directory.entries[directory.select(selector).unwrap()];
        let start = entry.offset as usize;
        assert_eq!(&rebuilt[start..start + entry.size as usize], expected);
    }
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh1_ard_resource_patches_compose_install_and_restore_exact_originals() {
    const LOW: &[u8] = b"0: first.mdls\n";
    const HIGH: &[u8] = b"0: final.mdls\n1: final.mset\n";
    const CONTENT: &[(&str, &[u8])] =
        &[("content/z-first.yml", LOW), ("content/a-second.yml", HIGH)];
    let fixture = Fixture::new();
    let original = plaintext_pair_with_bar("room0.ard", &kh1_ard_fixture());
    fs::write(fixture.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![ard_resource_patch_operation("test.ard", CONTENT)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    assert_eq!(&rebuilt[160..170], b"final.mdls");
    assert_eq!(&rebuilt[192..202], b"final.mset");
    assert!(rebuilt[170..192].iter().all(|byte| *byte == 0));
    assert_eq!(&rebuilt[224..], &kh1_ard_fixture()[224..]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh1_ard_resource_rejects_wrong_game_and_target_before_staging() {
    const YAML: &[u8] = b"0: final.mdls\n";
    let kh1 = Fixture::new();
    let mut wrong_target = ard_resource_patch_operation("test.ard", &[("content/edit.yml", YAML)]);
    wrong_target.target = AssetTarget::Path(VirtualPath::new("room0.bin").unwrap());
    let kh1_plan = PatchPlan::new(kh1.id, vec![wrong_target]).unwrap();
    assert!(matches!(
        kh1.adapter().validate_plan(&kh1_plan, &mut |_| true),
        Err(Error::Unsupported(_))
    ));
    assert_eq!(fs::read_dir(&kh1.stage).unwrap().count(), 0);

    let kh2 = Kh2Fixture::new();
    let kh2_plan = PatchPlan::new(
        kh2.id,
        vec![ard_resource_patch_operation(
            "test.ard",
            &[("content/edit.yml", YAML)],
        )],
    )
    .unwrap();
    assert!(matches!(
        kh2.adapter().validate_plan(&kh2_plan, &mut |_| true),
        Err(Error::Unsupported(_))
    ));
    assert_eq!(fs::read_dir(&kh2.stage).unwrap().count(), 0);
}

#[test]
fn root_object_patches_compose_install_and_restore_exact_originals() {
    const LOW: &[u8] = b"1: { ModelName: LOW }";
    const HIGH: &[u8] = b"1: { AnimationName: HIGH }";
    const CONTENT: &[(&str, &[u8])] = &[("content/low.yml", LOW), ("content/high.yml", HIGH)];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00objentry.bin", &object_table_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            object_patch_operation_from("test.object-low", "content/low.yml", LOW),
            object_patch_operation_from("test.object-high", "content/high.yml", HIGH),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    assert_eq!(&rebuilt[16..19], b"LOW");
    assert_eq!(&rebuilt[48..52], b"HIGH");
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn invalid_root_object_patch_fails_without_staging_or_game_changes() {
    const YAML: &[u8] = b"1: { UnknownField: true }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00objentry.bin", &object_table_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![object_patch_operation_from(
            "test.object-invalid",
            "content/invalid.yml",
            YAML,
        )],
    )
    .unwrap();
    assert!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
            .is_err()
    );
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn root_selection_patches_compose_install_and_restore_exact_originals() {
    const LOW: &[u8] = b"- Id: 1\n  ChoiceNum: 1\n  ChoiceDefault: 0\n  Choice: [{ Id: 2, MessageId: 100 }]\n  BaseSequence: -1\n  TitleSequence: 13\n  Information: 14\n  EntryId: 15\n  Task: -16\n  PauseMode: 1\n  Flag: 1\n  SoundPause: 19\n  Padding: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]\n";
    const HIGH: &[u8] = b"- Id: 1\n  ChoiceNum: 1\n  ChoiceDefault: 0\n  Choice: [{ Id: 3, MessageId: 200 }]\n  BaseSequence: -2\n  TitleSequence: 14\n  Information: 15\n  EntryId: 16\n  Task: -17\n  PauseMode: 2\n  Flag: 0\n  SoundPause: 20\n  Padding: [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]\n";
    const CONTENT: &[(&str, &[u8])] = &[("content/low.yml", LOW), ("content/high.yml", HIGH)];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("14mission.bin", &selection_table_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            selection_patch_operation_from("test.selection-low", "content/low.yml", LOW),
            selection_patch_operation_from("test.selection-high", "content/high.yml", HIGH),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    assert_eq!(u16::from_le_bytes(rebuilt[12..14].try_into().unwrap()), 3);
    assert_eq!(u16::from_le_bytes(rebuilt[14..16].try_into().unwrap()), 200);
    assert_eq!(rebuilt[0x27 + 8], 1);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn invalid_root_selection_patch_fails_without_staging_or_game_changes() {
    const YAML: &[u8] = b"- Id: 1\n  ChoiceNum: 5\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("14mission.bin", &selection_table_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![selection_patch_operation_from(
            "test.selection-invalid",
            "content/invalid.yml",
            YAML,
        )],
    )
    .unwrap();
    assert!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
            .is_err()
    );
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn root_jigsaw_patches_compose_install_and_restore_exact_originals() {
    const LOW: &[u8] = b"- Picture: Heart\n  Part: 1\n  Text: 200\n  World: Agrabah\n";
    const HIGH: &[u8] = b"- Picture: Heart\n  Part: 1\n  Text: 300\n  World: The World That Never Was\n- Picture: Sunset\n  Part: 2\n  Text: 400\n";
    const CONTENT: &[(&str, &[u8])] = &[("content/low.yml", LOW), ("content/high.yml", HIGH)];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("15jigsaw.bin", &jigsaw_table_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            jigsaw_patch_operation_from("test.jigsaw-low", "content/low.yml", LOW),
            jigsaw_patch_operation_from("test.jigsaw-high", "content/high.yml", HIGH),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    assert_eq!(u32::from_le_bytes(rebuilt[4..8].try_into().unwrap()), 2);
    assert_eq!(&rebuilt[8..13], &[1, 1, 44, 1, 18]);
    assert_eq!(&rebuilt[18..23], &[5, 2, 144, 1, 0]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn invalid_or_cancelled_root_jigsaw_patch_fails_without_staging_or_game_changes() {
    const INVALID: &[u8] = b"- Picture: Unknown\n  Part: 1\n";
    const VALID: &[u8] = b"- Picture: Heart\n  Part: 1\n  Text: 200\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("15jigsaw.bin", &jigsaw_table_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let invalid_plan = PatchPlan::new(
        fixture.id,
        vec![jigsaw_patch_operation_from(
            "test.jigsaw-invalid",
            "content/invalid.yml",
            INVALID,
        )],
    )
    .unwrap();
    assert!(
        fixture
            .adapter()
            .prepare(
                &invalid_plan,
                &Provider(INVALID),
                &fixture.stage,
                &mut |_| true
            )
            .is_err()
    );
    let cancelled_plan = PatchPlan::new(
        fixture.id,
        vec![jigsaw_patch_operation_from(
            "test.jigsaw-cancelled",
            "content/valid.yml",
            VALID,
        )],
    )
    .unwrap();
    assert!(
        fixture
            .adapter()
            .prepare(
                &cancelled_plan,
                &Provider(VALID),
                &fixture.stage,
                &mut |_| false
            )
            .is_err()
    );
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn message_patch_is_staged_inside_bar_and_never_changes_game_before_install() {
    let f = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("msg/us/sys.bar", &message_bar_fixture());
    fs::write(f.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(f.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let yaml = b"- id: 0x10\n  en: Hello\n- id: 0x20\n  en: New\n";
    let plan = PatchPlan::new(f.id, vec![message_patch_operation("msg/us/sys.bar", yaml)]).unwrap();
    let prepared = f
        .adapter()
        .prepare(&plan, &Provider(yaml), &f.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(f.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(f.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let messages = read_entry_bounded(
        &mut Cursor::new(&rebuilt),
        rebuilt.len() as u64,
        BarSelector::Named {
            kind: 2,
            name: *b"sys\0",
        },
        moogle_formats_kh2_message::MAX_MESSAGE_FILE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(messages[4..8].try_into().unwrap()), 2);
    assert_eq!(
        u32::from_le_bytes(messages[8..12].try_into().unwrap()),
        0x10
    );
    assert_eq!(
        u32::from_le_bytes(messages[16..20].try_into().unwrap()),
        0x20
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&f.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn message_patch_decodes_encoded_base_and_restores_exact_originals() {
    let fixture = Kh2Fixture::new();
    let original = encoded_pair_with_bar("msg/us/sys.bar", &message_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let yaml = b"- id: 0x10\n  en: Encoded\n- id: 0x20\n  en: Added\n";
    let plan = PatchPlan::new(
        fixture.id,
        vec![message_patch_operation("msg/us/sys.bar", yaml)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(yaml), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    assert_eq!(bundle.base_storage_code(), -2);
    let mut rebuilt = Vec::new();
    bundle
        .copy_decoded_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let messages = read_entry_bounded(
        &mut Cursor::new(&rebuilt),
        rebuilt.len() as u64,
        BarSelector::Named {
            kind: 2,
            name: *b"sys\0",
        },
        moogle_formats_kh2_message::MAX_MESSAGE_FILE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(messages[4..8].try_into().unwrap()), 2);
    assert_eq!(
        u32::from_le_bytes(messages[8..12].try_into().unwrap()),
        0x10
    );
    assert_eq!(
        u32::from_le_bytes(messages[16..20].try_into().unwrap()),
        0x20
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn spawnpoint_is_compiled_inside_bar_installed_and_rolled_back() {
    const YAML: &[u8] = b"- Type: 1\n  Id: 20\n  Entities:\n  - ObjectId: 570\n    PositionX: -370\n    PositionY: -410\n    PositionZ: 870\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &spawnpoint_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![spawnpoint_operation("kh2_room0.ard", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let spawn = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 12,
            name: *b"b_40",
        },
        moogle_formats_kh2_spawnpoint::MAX_SPAWNPOINT_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(
        spawn,
        moogle_formats_kh2_spawnpoint::compile_spawnpoint(YAML, &|| false).unwrap()
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn spawnpoint_signals_install_and_roll_back_exactly() {
    const YAML: &[u8] = b"- Signals: [{ SignalId: 4660, Argument: 22136, Action: 9 }]\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &spawnpoint_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![spawnpoint_operation("kh2_room0.ard", YAML)],
    )
    .unwrap();

    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let spawn = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 12,
            name: *b"b_40",
        },
        moogle_formats_kh2_spawnpoint::MAX_SPAWNPOINT_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(
        spawn,
        moogle_formats_kh2_spawnpoint::compile_spawnpoint(YAML, &|| false).unwrap()
    );
    assert_eq!(&spawn[52..56], &[0x34, 0x12, 0x78, 0x56]);
    assert_eq!(&spawn[56..60], &[9, 0, 0, 0]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn area_script_is_patched_inside_bar_installed_and_rolled_back() {
    const SCRIPT: &[u8] = b"Program 2\nMapVisibility 0xffffffff 1\nIf Entrance 5\n StatusFlag5\n\nProgram 3\nBgm Default Default\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &area_script_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![area_script_operation("kh2_room0.ard", SCRIPT)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(SCRIPT), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let script = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 13,
            name: *b"evt\0",
        },
        moogle_formats_kh2_areascript::MAX_AREA_SCRIPT_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(&script[..8], &[1, 0, 8, 0, 0xaa, 0xbb, 0xcc, 0xdd]);
    assert_eq!(u16::from_le_bytes([script[8], script[9]]), 2);
    assert_eq!(&script[12..16], &[1, 0, 2, 0]);
    assert_eq!(&script[16..24], &[0xff, 0xff, 0xff, 0xff, 1, 0, 0, 0]);
    assert_eq!(&script[24..28], &[0x1c, 0, 2, 0]);
    assert_eq!(u16::from_le_bytes([script[36], script[37]]), 3);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn unsupported_area_script_fails_before_installation_changes() {
    const SCRIPT: &[u8] = b"Program 2\nUnsupportedCommand 7\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &area_script_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![area_script_operation("kh2_room0.ard", SCRIPT)],
    )
    .unwrap();

    assert!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(SCRIPT), &fixture.stage, &mut |_| true)
            .is_err()
    );
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn area_scripts_compose_low_to_high_precedence() {
    const LOW: &[u8] = b"Program 2\nMapScript 3\n";
    const HIGH: &[u8] = b"Program 2\nMapScript 9\n";
    const CONTENT: &[(&str, &[u8])] = &[("content/low.asm", LOW), ("content/high.asm", HIGH)];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &area_script_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            area_script_operation_from("kh2_room0.ard", "test.area-low", "content/low.asm", LOW),
            area_script_operation_from("kh2_room0.ard", "test.area-high", "content/high.asm", HIGH),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let script = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 13,
            name: *b"evt\0",
        },
        moogle_formats_kh2_areascript::MAX_AREA_SCRIPT_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(&script[16..20], &[9, 0, 0, 0]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn japanese_message_patch_installs_and_rolls_back_transactionally() {
    const YAML: &[u8] = "- id: 0x10\n  jp: ロビー珍何係\n".as_bytes();
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("msg/jp/sys.bar", &message_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![message_patch_operation_with_language(
            "msg/jp/sys.bar",
            YAML,
            MessageLanguage::Japanese,
        )],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let messages = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"sys\0",
        },
        moogle_formats_kh2_message::MAX_MESSAGE_FILE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(
        &messages[16..],
        &[
            0x19, 0x0a, 0x19, 0x1e, 0x55, 0x1a, 0x00, 0x1b, 0x00, 0x1c, 0x00, 0x00
        ]
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn message_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"- id: 0x10\n  en: Lower\n- id: 0x20\n  en: Added\n";
    const HIGHER: &[u8] = b"- id: 0x10\n  en: Higher\n";
    const CONTENT: &[(&str, &[u8])] =
        &[("content/lower.yml", LOWER), ("content/higher.yml", HIGHER)];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("msg/us/sys.bar", &message_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            message_patch_operation_from(
                "msg/us/sys.bar",
                "test.message-lower",
                "content/lower.yml",
                LOWER,
            ),
            message_patch_operation_from(
                "msg/us/sys.bar",
                "test.message-higher",
                "content/higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let messages = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"sys\0",
        },
        moogle_formats_kh2_message::MAX_MESSAGE_FILE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(messages[4..8].try_into().unwrap()), 2);
    let first_offset = u32::from_le_bytes(messages[12..16].try_into().unwrap()) as usize;
    let second_offset = u32::from_le_bytes(messages[20..24].try_into().unwrap()) as usize;
    assert_eq!(messages[first_offset], 0x35); // uppercase H from the higher patch
    assert_eq!(messages[second_offset], 0x2e); // uppercase A retained from lower patch
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn archive_recipes_for_distinct_entries_compose_in_plan_order() {
    let f = Fixture::new();
    let original = plaintext_bar_pair("room0.ard");
    fs::write(f.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(f.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        f.id,
        vec![
            archive_operation("room0.ard", ArchiveEntrySelector::Position(0), b"shared"),
            archive_operation("room0.ard", ArchiveEntrySelector::Position(1), b"shared"),
        ],
    )
    .unwrap();
    let prepared = f
        .adapter()
        .prepare(&plan, &Provider(b"shared"), &f.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(f.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut pkg = File::open(f.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let directory = read_directory(&mut Cursor::new(&rebuilt), rebuilt.len() as u64).unwrap();
    for position in 0..2 {
        let entry = &directory.entries[directory.select(BarSelector::Position(position)).unwrap()];
        let start = entry.offset as usize;
        assert_eq!(&rebuilt[start..start + entry.size as usize], b"shared");
    }
    drop(pkg);
    drop(prepared);
    FileInstaller::open_existing(&f.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn named_copy_leaf_appends_transactionally_and_restores_the_original_bar() {
    let fixture = Fixture::new();
    let original = plaintext_bar_pair("room0.ard");
    fs::write(fixture.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![archive_operation(
            "room0.ard",
            ArchiveEntrySelector::Named {
                kind: 22,
                name: *b"EVT0",
            },
            b"new-event",
        )],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(b"new-event"), &fixture.stage, &mut |_| {
            true
        })
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let directory = read_directory(&mut Cursor::new(&rebuilt), rebuilt.len() as u64).unwrap();
    assert_eq!(directory.entries.len(), 3);
    let appended = &directory.entries[directory
        .select(BarSelector::Named {
            kind: 22,
            name: *b"EVT0",
        })
        .unwrap()];
    assert_eq!(
        &rebuilt[appended.offset as usize..(appended.offset + appended.size) as usize],
        b"new-event"
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn archive_recipe_fails_closed_for_opaque_base_and_invalid_selector() {
    let f = Fixture::new();
    let plan = PatchPlan::new(
        f.id,
        vec![archive_operation(
            "room0.ard",
            ArchiveEntrySelector::Position(0),
            b"new",
        )],
    )
    .unwrap();
    assert!(
        f.adapter()
            .prepare(&plan, &Provider(b"new"), &f.stage, &mut |_| true)
            .is_err()
    );
    assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
    f.assert_original();

    let original = plaintext_bar_pair("room0.ard");
    fs::write(f.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(f.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let invalid = PatchPlan::new(
        f.id,
        vec![archive_operation(
            "room0.ard",
            ArchiveEntrySelector::Position(99),
            b"new",
        )],
    )
    .unwrap();
    assert!(
        f.adapter()
            .prepare(&invalid, &Provider(b"new"), &f.stage, &mut |_| true)
            .is_err()
    );
    assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(f.game.join("Image/dt/kh1_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn archive_recipe_cancellation_removes_every_partial_stage() {
    let f = Fixture::new();
    let original = plaintext_bar_pair("room0.ard");
    fs::write(f.game.join("Image/dt/kh1_first.hed"), &original.0).unwrap();
    fs::write(f.game.join("Image/dt/kh1_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        f.id,
        vec![archive_operation(
            "room0.ard",
            ArchiveEntrySelector::Position(1),
            b"new-two",
        )],
    )
    .unwrap();
    let mut total = 0;
    drop(
        f.adapter()
            .prepare(&plan, &Provider(b"new-two"), &f.stage, &mut |_| {
                total += 1;
                true
            })
            .unwrap(),
    );
    for stop in 0..total {
        let mut calls = 0;
        assert!(
            f.adapter()
                .prepare(&plan, &Provider(b"new-two"), &f.stage, &mut |_| {
                    let proceed = calls != stop;
                    calls += 1;
                    proceed
                })
                .is_err(),
            "cancel {stop}"
        );
        assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
        assert_eq!(
            fs::read(f.game.join("Image/dt/kh1_first.pkg")).unwrap(),
            original.1
        );
    }
}

#[test]
fn lua_and_assets_share_one_recoverable_snapshot_including_a_new_script_directory() {
    for assets in [false, true] {
        let f = Fixture::new();
        let plan = if assets {
            f.plan(None)
        } else {
            PatchPlan::new(f.id, vec![]).unwrap()
        };
        let prepared = f
            .adapter()
            .prepare(
                &plan,
                &Provider(b"replacement voice"),
                &f.stage,
                &mut |_| true,
            )
            .unwrap()
            .with_lua_backend(
                lua_backend::BackendFiles::synthetic(&f.game),
                &lua_backend::inspect_installation(&f.game, &[], GAME, true, &[], &mut |_| true)
                    .unwrap(),
                &mut |_| true,
            )
            .unwrap();
        let id = prepared
            .install(&mut |_| true, &mut |_| InstallControl::Continue)
            .unwrap();
        for name in lua_backend::OWNED_FILES {
            assert!(f.game.join(name).is_file());
        }
        let mut installer = FileInstaller::open_existing(&f.game).unwrap().unwrap();
        installer
            .verify_committed(id, &mut |_| InstallControl::Continue)
            .unwrap();
        installer
            .rollback(id, &mut |_| InstallControl::Continue)
            .unwrap();
        f.assert_original();
        for name in lua_backend::OWNED_FILES {
            assert!(!f.game.join(name).exists());
        }
        assert!(!f.game.join(lua_backend::SCRIPT_DIR).exists());
    }
}

#[test]
fn builds_installs_and_restores_only_affected_pair_without_extracting_game() {
    let f = Fixture::new();
    let adapter = f.adapter();
    let plan = f.plan(None);
    let prepared = adapter
        .prepare(
            &plan,
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(prepared.build().changes.len(), 2);
    f.assert_original();
    let staged = prepared.build().staging_root.clone();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let h = fs::read(f.game.join("Image/dt/kh1_first.hed")).unwrap();
    let mut p = File::open(f.game.join("Image/dt/kh1_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(h), p.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut p, &index.entries()[0]).unwrap();
    assert_eq!(bundle.sections[0].storage_code, -2);
    assert_eq!(bundle.sections[0].decoded_size, 17);
    p.seek(SeekFrom::Start(bundle.sections[0].physical_offset))
        .unwrap();
    let mut actual = [0; 17];
    p.read_exact(&mut actual).unwrap();
    assert_eq!(&actual, b"replacement voice");
    drop(p);
    drop(prepared);
    assert!(!staged.exists()); // durable installer snapshot must survive this
    let mut installer = FileInstaller::open(&f.game, f.id).unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    f.assert_original();
    assert_eq!(
        installer.transactions().unwrap()[0].state(),
        TransactionState::RolledBack
    );
}

fn prepare_loader(f: &Fixture, reviewed: &lua_backend::LoaderState) -> PreparedKh1Build {
    f.adapter()
        .prepare(
            &f.plan(None),
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true,
        )
        .unwrap()
        .with_lua_backend(
            lua_backend::BackendFiles::synthetic(&f.game),
            reviewed,
            &mut |_| true,
        )
        .unwrap()
}

fn existing_loader(f: &Fixture) -> lua_backend::LoaderState {
    fs::write(f.game.join("DBGHELP.dll"), b"original opaque loader").unwrap();
    fs::write(
        f.game.join("LuaBackend.toml"),
        b"original opaque configuration",
    )
    .unwrap();
    fs::create_dir(f.game.join("scripts")).unwrap();
    fs::write(
        f.game.join("scripts/unrelated.lua"),
        b"do not run or change",
    )
    .unwrap();
    lua_backend::inspect_installation(&f.game, &[], GAME, true, &[], &mut |_| true).unwrap()
}

fn synthetic_amd64_dll(marker: u8) -> Vec<u8> {
    let pe_offset = 0x80_usize;
    let optional_size = 0xf0_u16;
    let mut bytes = vec![marker; pe_offset + 24 + usize::from(optional_size)];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[0x3c..0x40].copy_from_slice(&(pe_offset as u32).to_le_bytes());
    bytes[pe_offset..pe_offset + 4].copy_from_slice(b"PE\0\0");
    bytes[pe_offset + 4..pe_offset + 6].copy_from_slice(&0x8664_u16.to_le_bytes());
    bytes[pe_offset + 6..pe_offset + 8].copy_from_slice(&1_u16.to_le_bytes());
    bytes[pe_offset + 20..pe_offset + 22].copy_from_slice(&optional_size.to_le_bytes());
    bytes[pe_offset + 22..pe_offset + 24].copy_from_slice(&0x2022_u16.to_le_bytes());
    bytes[pe_offset + 24..pe_offset + 26].copy_from_slice(&0x20b_u16.to_le_bytes());
    bytes
}

#[test]
fn existing_panacea_runtime_is_preserved_while_lua_configuration_is_transactional() {
    let f = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    let backend = synthetic_amd64_dll(0x62);
    let settings = b"mod_path=C:\\mods\n\nenable_cache=True\n";
    let original_config = b"original LuaBackend configuration";
    fs::write(f.game.join("DBGHELP.dll"), &panacea).unwrap();
    fs::write(f.game.join("LuaBackend.dll"), &backend).unwrap();
    fs::write(f.game.join("panacea_settings.txt"), settings).unwrap();
    fs::write(f.game.join("LuaBackend.toml"), original_config).unwrap();
    let reviewed =
        lua_backend::inspect_installation(&f.game, &[], GAME, true, &[], &mut |_| true).unwrap();
    assert!(reviewed.reuses_existing_runtime());
    assert_eq!(reviewed.replacement_files(), ["LuaBackend.toml"]);

    let built = f
        .adapter()
        .prepare(
            &f.plan(None),
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true,
        )
        .unwrap()
        .with_lua_backend(
            lua_backend::BackendFiles::synthetic_existing(&f.game),
            &reviewed,
            &mut |_| true,
        )
        .unwrap();
    let destinations = built
        .build()
        .changes
        .iter()
        .map(|change| change.destination.as_path().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    assert!(!destinations.iter().any(|path| path == "DBGHELP.dll"));
    assert!(destinations.iter().any(|path| path == "LuaBackend.toml"));
    assert!(
        destinations
            .iter()
            .any(|path| path == ".moogle-lua-kh1/profile.lua")
    );

    fs::write(f.game.join("LuaBackend.dll"), synthetic_amd64_dll(0x63)).unwrap();
    assert!(
        built
            .install(&mut |_| true, &mut |_| InstallControl::Continue)
            .is_err()
    );
    assert_eq!(
        fs::read(f.game.join("LuaBackend.toml")).unwrap(),
        original_config
    );
    assert!(!f.game.join(lua_backend::SCRIPT_DIR).exists());
    fs::write(f.game.join("LuaBackend.dll"), &backend).unwrap();

    let id = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(fs::read(f.game.join("DBGHELP.dll")).unwrap(), panacea);
    assert_eq!(fs::read(f.game.join("LuaBackend.dll")).unwrap(), backend);
    assert_eq!(
        fs::read(f.game.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_ne!(
        fs::read(f.game.join("LuaBackend.toml")).unwrap(),
        original_config
    );

    FileInstaller::open_existing(&f.game)
        .unwrap()
        .unwrap()
        .rollback(id, &mut |_| InstallControl::Continue)
        .unwrap();
    f.assert_original();
    assert_eq!(fs::read(f.game.join("DBGHELP.dll")).unwrap(), panacea);
    assert_eq!(fs::read(f.game.join("LuaBackend.dll")).unwrap(), backend);
    assert_eq!(
        fs::read(f.game.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_eq!(
        fs::read(f.game.join("LuaBackend.toml")).unwrap(),
        original_config
    );
    assert!(!f.game.join(lua_backend::SCRIPT_DIR).exists());
}

#[test]
fn native_plugin_and_game_assets_share_one_recoverable_transaction() {
    let f = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    let plugin_bytes = synthetic_amd64_dll(0x72);
    let companion_bytes = b"enabled=true\r\n";
    let settings = b"mod_path=C:\\user-mods\r\n\r\nenable_cache=True\r\n";
    fs::write(f.game.join("DBGHELP.dll"), &panacea).unwrap();
    fs::write(f.game.join("panacea_settings.txt"), settings).unwrap();

    let plugin_content = ContentRef {
        package: ModId::new("test.native-plugin").unwrap(),
        path: VirtualPath::new("content/plugin.dll").unwrap(),
        size: plugin_bytes.len() as u64,
        digest: Digest::new(Sha256::digest(&plugin_bytes).into()),
    };
    let mut operations = f.plan(None).operations().to_vec();
    operations.push(PatchOperation {
        source_mod: plugin_content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("dlls/Example.DLL").unwrap()),
        action: PatchAction::Replace(plugin_content),
    });
    let companion_content = ContentRef {
        package: ModId::new("test.native-plugin").unwrap(),
        path: VirtualPath::new("content/plugin.cfg").unwrap(),
        size: companion_bytes.len() as u64,
        digest: Digest::new(Sha256::digest(companion_bytes).into()),
    };
    operations.push(PatchOperation {
        source_mod: companion_content.package.clone(),
        target: AssetTarget::Path(VirtualPath::new("dlls/config/Example.CFG").unwrap()),
        action: PatchAction::Replace(companion_content),
    });
    let plan = PatchPlan::new(f.id, operations).unwrap();
    let (asset_plan, scripts, plugins) = lua_backend::partition(&plan, GAME).unwrap();
    assert!(scripts.is_empty());
    assert_eq!(plugins.len(), 2);
    assert_eq!(
        plugins[0].destination,
        ".moogle-panacea/kh1/dll/example.dll"
    );
    assert_eq!(
        plugins[1].destination,
        ".moogle-panacea/kh1/dll/config/example.cfg"
    );

    let reviewed =
        lua_backend::inspect_installation(&f.game, &[], GAME, false, &plugins, &mut |_| true)
            .unwrap();
    assert!(reviewed.reuses_existing_runtime());
    assert_eq!(reviewed.replacement_files(), ["panacea_settings.txt"]);
    let provider = MapProvider(vec![
        ("content/voice".into(), b"replacement voice".to_vec()),
        ("content/plugin.dll".into(), plugin_bytes.clone()),
        ("content/plugin.cfg".into(), companion_bytes.to_vec()),
    ]);
    let runtime = lua_backend::BackendFiles::prepare_existing(
        &f.game,
        GAME,
        &[],
        &plugins,
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = f
        .adapter()
        .prepare(&asset_plan, &provider, &f.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let id = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let plugin_path = f.game.join(".moogle-panacea/kh1/dll/example.dll");
    let companion_path = f.game.join(".moogle-panacea/kh1/dll/config/example.cfg");
    assert_eq!(fs::read(&plugin_path).unwrap(), plugin_bytes);
    assert_eq!(fs::read(&companion_path).unwrap(), companion_bytes);
    assert_eq!(fs::read(f.game.join("DBGHELP.dll")).unwrap(), panacea);
    let active_settings = fs::read_to_string(f.game.join("panacea_settings.txt")).unwrap();
    assert!(active_settings.contains(".moogle-panacea"));
    assert!(active_settings.contains("enable_cache=True\r\n"));
    assert!(!f.game.join("LuaBackend.toml").exists());

    let mut installer = FileInstaller::open_existing(&f.game).unwrap().unwrap();
    installer
        .verify_committed(id, &mut |_| InstallControl::Continue)
        .unwrap();
    let journal = installer
        .transactions()
        .unwrap()
        .into_iter()
        .find(|journal| journal.id == id)
        .unwrap();
    let managed = journal
        .entries
        .iter()
        .map(|entry| {
            (
                entry.destination.as_path().to_string_lossy().into_owned(),
                entry.original_digest,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        lua_backend::inspect_installation(&f.game, &managed, GAME, false, &plugins, &mut |_| true,)
            .unwrap(),
        reviewed
    );
    installer
        .rollback(id, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(installer);
    f.assert_original();
    assert_eq!(
        fs::read(f.game.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert!(!plugin_path.exists());
    assert!(!companion_path.exists());
    assert_eq!(fs::read(f.game.join("DBGHELP.dll")).unwrap(), panacea);
}

#[test]
fn panacea_data_overlay_is_streamed_installed_and_restored_in_one_transaction() {
    let fixture = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    let settings = b"mod_path=C:\\user-mods\n\nenable_cache=True\n";
    fs::write(fixture.game.join("DBGHELP.dll"), &panacea).unwrap();
    fs::write(fixture.game.join("panacea_settings.txt"), settings).unwrap();

    let bytes = b"new virtual asset";
    let plan = PatchPlan::new(fixture.id, vec![operation("new/virtual/asset.bin", bytes)]).unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, false, false, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    let reviewed = lua_backend::inspect_installation_with_overlays(
        &fixture.game,
        &[],
        GAME,
        false,
        &[],
        &overlays,
        &mut |_| true,
    )
    .unwrap();
    let provider = Provider(bytes);
    let runtime = lua_backend::BackendFiles::prepare_existing_with_overlays(
        &fixture.game,
        GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = fixture
        .adapter()
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend_and_overlays(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let destination = fixture
        .game
        .join(".moogle-panacea/kh1/new/virtual/asset.bin");
    assert_eq!(fs::read(&destination).unwrap(), bytes);
    assert_eq!(fs::read(fixture.game.join("DBGHELP.dll")).unwrap(), panacea);
    assert!(
        fs::read_to_string(fixture.game.join("panacea_settings.txt"))
            .unwrap()
            .contains(".moogle-panacea")
    );

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert!(!destination.exists());
    assert_eq!(
        fs::read(fixture.game.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_eq!(fs::read(fixture.game.join("DBGHELP.dll")).unwrap(), panacea);
    fixture.assert_original();
}

#[test]
fn panacea_profile_cache_keeps_payload_outside_the_game_transaction() {
    let fixture = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    let settings = b"mod_path=C:\\user-mods\n\nenable_cache=True\n";
    fs::write(fixture.game.join("DBGHELP.dll"), &panacea).unwrap();
    fs::write(fixture.game.join("panacea_settings.txt"), settings).unwrap();

    let bytes = b"cached virtual asset";
    let plan = PatchPlan::new(fixture.id, vec![operation("new/virtual/asset.bin", bytes)]).unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, false, false, &mut |_| true)
        .unwrap();
    let reviewed = lua_backend::inspect_installation_with_overlays(
        &fixture.game,
        &[],
        GAME,
        false,
        &[],
        &overlays,
        &mut |_| true,
    )
    .unwrap();
    let provider = Provider(bytes);
    let cache = fixture.stage.join("profile-cache");
    let selection = Digest::new([0x42; 32]);
    let runtime = lua_backend::BackendFiles::prepare_existing_with_overlays(
        &fixture.game,
        GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays).with_profile_cache(&cache, selection),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = fixture
        .adapter()
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend_and_overlays(runtime, &reviewed, &mut |_| true)
        .unwrap();
    assert_eq!(built.build().changes.len(), 1);
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let cached = cache
        .join(selection.to_string())
        .join("content/kh1/new/virtual/asset.bin");
    assert_eq!(fs::read(&cached).unwrap(), bytes);
    assert!(
        !fixture
            .game
            .join(".moogle-panacea/kh1/new/virtual/asset.bin")
            .exists()
    );
    let active_settings = fs::read_to_string(fixture.game.join("panacea_settings.txt")).unwrap();
    assert!(active_settings.contains(&selection.to_string()));
    assert!(active_settings.contains("profile-cache"));
    assert!(lua_backend::verify_profile_cache(&cache, selection, &mut |_| true).unwrap());
    let mut changed = fs::read(&cached).unwrap();
    changed[0] ^= 0xff;
    fs::write(&cached, &changed).unwrap();
    assert!(!lua_backend::verify_profile_cache(&cache, selection, &mut |_| true).unwrap());
    fs::write(&cached, bytes).unwrap();
    // Cancelling is not evidence of damage and must not trigger a rebuild.
    assert!(matches!(
        lua_backend::verify_profile_cache(&cache, selection, &mut |_| false),
        Err(Error::Cancelled)
    ));

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_eq!(fs::read(&cached).unwrap(), bytes);
    fixture.assert_original();
}

#[test]
fn missing_panacea_is_installed_with_overlay_and_fully_restored() {
    let fixture = Fixture::new();
    let bytes = b"new virtual asset";
    let plan = PatchPlan::new(fixture.id, vec![operation("new/virtual/asset.bin", bytes)]).unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, false, false, &mut |_| true)
        .unwrap();
    let reviewed = lua_backend::inspect_installation_with_overlays(
        &fixture.game,
        &[],
        GAME,
        false,
        &[],
        &overlays,
        &mut |_| true,
    )
    .unwrap();
    assert!(reviewed.requires_panacea_install());
    assert!(reviewed.replacement_files().is_empty());

    let provider = Provider(bytes);
    let runtime = lua_backend::BackendFiles::synthetic_managed_panacea(
        &fixture.game,
        GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = fixture
        .adapter()
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend_and_overlays(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let destination = fixture
        .game
        .join(".moogle-panacea/kh1/new/virtual/asset.bin");
    assert_eq!(fs::read(&destination).unwrap(), bytes);
    assert!(fixture.game.join("DBGHELP.dll").is_file());
    assert!(fixture.game.join("dependencies/bass.dll").is_file());
    assert!(
        fs::read_to_string(fixture.game.join("panacea_settings.txt"))
            .unwrap()
            .contains(".moogle-panacea")
    );

    let mut installer = FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap();
    installer
        .verify_committed(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    let journal = installer
        .transactions()
        .unwrap()
        .into_iter()
        .find(|journal| journal.id == transaction)
        .unwrap();
    let managed = journal
        .entries
        .iter()
        .map(|entry| {
            (
                entry.destination.as_path().to_string_lossy().into_owned(),
                entry.original_digest,
            )
        })
        .collect::<Vec<_>>();
    let managed_review = lua_backend::inspect_installation_with_overlays(
        &fixture.game,
        &managed,
        GAME,
        false,
        &[],
        &overlays,
        &mut |_| true,
    )
    .unwrap();
    assert!(managed_review.requires_panacea_install());
    assert!(!managed_review.reuses_existing_runtime());
    assert_eq!(managed_review.originals(), reviewed.originals());
    assert_eq!(
        managed_review.runtime_identity(),
        reviewed.runtime_identity()
    );

    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(installer);
    assert!(!destination.exists());
    assert!(!fixture.game.join("DBGHELP.dll").exists());
    assert!(!fixture.game.join("dependencies/bass.dll").exists());
    assert!(!fixture.game.join("panacea_settings.txt").exists());
    fixture.assert_original();
}

#[test]
fn missing_constructible_root_bar_is_prepared_installed_and_restored_as_an_overlay() {
    let fixture = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    let settings = b"mod_path=C:\\user-mods\n\nenable_cache=True\n";
    fs::write(fixture.game.join("DBGHELP.dll"), &panacea).unwrap();
    fs::write(fixture.game.join("panacea_settings.txt"), settings).unwrap();

    let payload = b"new root BAR entry";
    let plan = PatchPlan::new(
        fixture.id,
        vec![archive_operation(
            "new/root.bar",
            ArchiveEntrySelector::Named {
                kind: 7,
                name: *b"NEW0",
            },
            payload,
        )],
    )
    .unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, false, false, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert!(matches!(
        overlays[0].content,
        lua_backend::OverlayContent::Archive { base: None, .. }
    ));
    let reviewed = lua_backend::inspect_installation_with_overlays(
        &fixture.game,
        &[],
        GAME,
        false,
        &[],
        &overlays,
        &mut |_| true,
    )
    .unwrap();
    let provider = Provider(payload);
    let runtime = lua_backend::BackendFiles::prepare_existing_with_overlays(
        &fixture.game,
        GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = fixture
        .adapter()
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend_and_overlays(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let destination = fixture.game.join(".moogle-panacea/kh1/new/root.bar");
    let bytes = fs::read(&destination).unwrap();
    let length = bytes.len() as u64;
    assert_eq!(
        read_entry_bounded(
            &mut Cursor::new(bytes),
            length,
            BarSelector::Named {
                kind: 7,
                name: *b"NEW0",
            },
            1024,
            &|| false,
        )
        .unwrap(),
        payload
    );

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert!(!destination.exists());
    assert_eq!(
        fs::read(fixture.game.join("panacea_settings.txt")).unwrap(),
        settings
    );
    assert_eq!(fs::read(fixture.game.join("DBGHELP.dll")).unwrap(), panacea);
    fixture.assert_original();
}

#[test]
fn existing_root_bar_recipe_is_materialized_as_an_overlay_without_rebuilding_packages() {
    let fixture = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    fs::write(fixture.game.join("DBGHELP.dll"), &panacea).unwrap();
    fs::write(
        fixture.game.join("panacea_settings.txt"),
        b"mod_path=C:\\user-mods\n",
    )
    .unwrap();

    let original = plaintext_bar_pair("room0.ard");
    let hed_path = fixture.game.join("Image/dt/kh1_first.hed");
    let pkg_path = fixture.game.join("Image/dt/kh1_first.pkg");
    fs::write(&hed_path, &original.0).unwrap();
    fs::write(&pkg_path, &original.1).unwrap();
    let replacement = b"overlay-two";
    let plan = PatchPlan::new(
        fixture.id,
        vec![archive_operation(
            "room0.ard",
            ArchiveEntrySelector::Position(1),
            replacement,
        )],
    )
    .unwrap();
    let adapter = fixture.adapter();
    let (native, overlays) = adapter
        .partition_panacea_overlays(&plan, true, true, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert!(matches!(
        &overlays[0].content,
        lua_backend::OverlayContent::OriginalArchive { .. }
    ));

    let provider = Provider(replacement);
    let reviewed = lua_backend::inspect_installation_with_overlays(
        &fixture.game,
        &[],
        GAME,
        false,
        &[],
        &overlays,
        &mut |_| true,
    )
    .unwrap();
    let runtime = lua_backend::BackendFiles::prepare_existing_with_overlays(
        &fixture.game,
        GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays).with_originals(&adapter),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = adapter
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend_and_overlays(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    assert_eq!(fs::read(&hed_path).unwrap(), original.0);
    assert_eq!(fs::read(&pkg_path).unwrap(), original.1);
    let destination = fixture.game.join(".moogle-panacea/kh1/room0.ard");
    let bytes = fs::read(&destination).unwrap();
    let length = bytes.len() as u64;
    assert_eq!(
        read_entry_bounded(
            &mut Cursor::new(&bytes),
            length,
            BarSelector::Position(0),
            1024,
            &|| false,
        )
        .unwrap(),
        b"old1"
    );
    assert_eq!(
        read_entry_bounded(
            &mut Cursor::new(bytes),
            length,
            BarSelector::Position(1),
            1024,
            &|| false,
        )
        .unwrap(),
        replacement
    );

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert!(!destination.exists());
    assert_eq!(fs::read(hed_path).unwrap(), original.0);
    assert_eq!(fs::read(pkg_path).unwrap(), original.1);
}

#[test]
fn existing_root_list_patches_are_materialized_as_one_overlay_without_rebuilding_packages() {
    const YAML: &[u8] = b"- Id: 7\n  Unlock: FreeDevelopment3\n  Rank: 9\n  Item: 321\n";
    let fixture = Kh2Fixture::new();
    fs::write(fixture.game.join("DBGHELP.dll"), synthetic_amd64_dll(0x31)).unwrap();
    fs::write(
        fixture.game.join("panacea_settings.txt"),
        b"mod_path=C:\\user-mods\n",
    )
    .unwrap();

    let original = plaintext_pair_with_bar("synthesis.bin", &synthesis_recipe_table_fixture());
    let hed_path = fixture.game.join("Image/dt/kh2_first.hed");
    let pkg_path = fixture.game.join("Image/dt/kh2_first.pkg");
    fs::write(&hed_path, &original.0).unwrap();
    fs::write(&pkg_path, &original.1).unwrap();
    let operation = root_synthesis_recipe_patch_operation(YAML);
    let plan = PatchPlan::new(fixture.id, vec![operation.clone(), operation]).unwrap();
    let adapter = fixture.adapter();
    let (native, overlays) = adapter
        .partition_panacea_overlays(&plan, true, true, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert!(matches!(
        &overlays[0].content,
        lua_backend::OverlayContent::OriginalListPatch { patches, .. } if patches.len() == 2
    ));

    let provider = Provider(YAML);
    let reviewed = lua_backend::inspect_installation_with_overlays(
        &fixture.game,
        &[],
        KH2_GAME,
        false,
        &[],
        &overlays,
        &mut |_| true,
    )
    .unwrap();
    let runtime = lua_backend::BackendFiles::prepare_existing_with_overlays(
        &fixture.game,
        KH2_GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays).with_originals(&adapter),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = adapter
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend_and_overlays(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    assert_eq!(fs::read(&hed_path).unwrap(), original.0);
    assert_eq!(fs::read(&pkg_path).unwrap(), original.1);
    let destination = fixture.game.join(".moogle-panacea/kh2/synthesis.bin");
    let table = fs::read(&destination).unwrap();
    assert_eq!(u16::from_le_bytes(table[16..18].try_into().unwrap()), 7);
    assert_eq!(table[18], 3);
    assert_eq!(table[19], 9);
    assert_eq!(u16::from_le_bytes(table[20..22].try_into().unwrap()), 321);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert!(!destination.exists());
    assert_eq!(fs::read(hed_path).unwrap(), original.0);
    assert_eq!(fs::read(pkg_path).unwrap(), original.1);
}

#[test]
fn copy_original_is_materialized_as_an_overlay_without_rebuilding_packages() {
    let fixture = Fixture::new();
    fs::write(fixture.game.join("DBGHELP.dll"), synthetic_amd64_dll(0x31)).unwrap();
    fs::write(
        fixture.game.join("panacea_settings.txt"),
        b"mod_path=C:\\user-mods\n",
    )
    .unwrap();
    let source_pkg = fixture.game.join("Image/dt/kh1_second.pkg");
    let mut source_bytes = fs::read(&source_pkg).unwrap();
    source_bytes[64..68].fill(0xc3);
    fs::write(&source_pkg, &source_bytes).unwrap();
    let target_hed = fixture.game.join("Image/dt/kh1_first.hed");
    let target_pkg = fixture.game.join("Image/dt/kh1_first.pkg");
    let original_hed = fs::read(&target_hed).unwrap();
    let original_pkg = fs::read(&target_pkg).unwrap();

    let plan = PatchPlan::new(
        fixture.id,
        vec![PatchOperation {
            source_mod: ModId::new("test.original-overlay").unwrap(),
            target: AssetTarget::Path(VirtualPath::new("room0.ard").unwrap()),
            action: PatchAction::CopyOriginal(AssetTarget::Path(
                VirtualPath::new("room1.ard").unwrap(),
            )),
        }],
    )
    .unwrap();
    let adapter = fixture.adapter();
    let expected = adapter
        .read_original_asset(
            &AssetTarget::Path(VirtualPath::new("room1.ard").unwrap()),
            &mut |_| true,
        )
        .unwrap();
    let (native, overlays) = adapter
        .partition_panacea_overlays(&plan, true, true, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert!(matches!(
        &overlays[0].content,
        lua_backend::OverlayContent::Original(_)
    ));

    let provider = Provider(b"");
    let reviewed = lua_backend::inspect_installation_with_overlays(
        &fixture.game,
        &[],
        GAME,
        false,
        &[],
        &overlays,
        &mut |_| true,
    )
    .unwrap();
    let runtime = lua_backend::BackendFiles::prepare_existing_with_overlays(
        &fixture.game,
        GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays).with_originals(&adapter),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = adapter
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend_and_overlays(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    assert_eq!(fs::read(&target_hed).unwrap(), original_hed);
    assert_eq!(fs::read(&target_pkg).unwrap(), original_pkg);
    assert_eq!(fs::read(&source_pkg).unwrap(), source_bytes);
    let destination = fixture.game.join(".moogle-panacea/kh1/room0.ard");
    assert_eq!(fs::read(&destination).unwrap(), expected);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert!(!destination.exists());
    assert_eq!(fs::read(target_hed).unwrap(), original_hed);
    assert_eq!(fs::read(target_pkg).unwrap(), original_pkg);
    assert_eq!(fs::read(source_pkg).unwrap(), source_bytes);
}

#[test]
fn legacy_container_snapshots_keep_derived_operations_in_the_native_plan() {
    let fixture = Fixture::new();
    let copy = PatchOperation {
        source_mod: ModId::new("test.original-native").unwrap(),
        target: AssetTarget::Path(VirtualPath::new("room0.ard").unwrap()),
        action: PatchAction::CopyOriginal(AssetTarget::Path(
            VirtualPath::new("room1.ard").unwrap(),
        )),
    };
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            copy,
            ard_resource_patch_operation(
                "test.ard-native",
                &[("content/resources.yml", b"- Index: 0\n  Name: new.mdls\n")],
            ),
        ],
    )
    .unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, true, false, &mut |_| true)
        .unwrap();
    assert_eq!(native.operations().len(), 2);
    assert!(overlays.is_empty());
}

#[test]
fn missing_root_bar_recipe_can_use_a_preceding_verified_replacement_as_its_base() {
    let fixture = Fixture::new();
    let panacea = synthetic_amd64_dll(0x31);
    fs::write(fixture.game.join("DBGHELP.dll"), &panacea).unwrap();
    fs::write(
        fixture.game.join("panacea_settings.txt"),
        b"mod_path=C:\\user-mods\n",
    )
    .unwrap();

    let original_bar = bar_fixture();
    let replacement = b"updated second entry";
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            operation("new/with-base.bar", &original_bar),
            archive_operation(
                "new/with-base.bar",
                ArchiveEntrySelector::Position(1),
                replacement,
            ),
        ],
    )
    .unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, false, false, &mut |_| true)
        .unwrap();
    assert!(native.operations().is_empty());
    assert!(matches!(
        &overlays[0].content,
        lua_backend::OverlayContent::Archive { base: Some(_), .. }
    ));
    let provider = MapProvider(vec![
        ("content/voice".into(), original_bar),
        ("content/archive-entry".into(), replacement.to_vec()),
    ]);
    let reviewed = lua_backend::inspect_installation_with_overlays(
        &fixture.game,
        &[],
        GAME,
        false,
        &[],
        &overlays,
        &mut |_| true,
    )
    .unwrap();
    let runtime = lua_backend::BackendFiles::prepare_existing_with_overlays(
        &fixture.game,
        GAME,
        lua_backend::BackendInputs::new(&[], &[], &overlays),
        &provider,
        &mut |_| true,
    )
    .unwrap();
    let built = fixture
        .adapter()
        .prepare(&native, &provider, &fixture.stage, &mut |_| true)
        .unwrap()
        .with_lua_backend_and_overlays(runtime, &reviewed, &mut |_| true)
        .unwrap();
    let transaction = built
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let destination = fixture.game.join(".moogle-panacea/kh1/new/with-base.bar");
    let bytes = fs::read(&destination).unwrap();
    let length = bytes.len() as u64;
    assert_eq!(
        read_entry_bounded(
            &mut Cursor::new(&bytes),
            length,
            BarSelector::Position(0),
            1024,
            &|| false,
        )
        .unwrap(),
        b"old1"
    );
    assert_eq!(
        read_entry_bounded(
            &mut Cursor::new(bytes),
            length,
            BarSelector::Position(1),
            1024,
            &|| false,
        )
        .unwrap(),
        replacement
    );

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert!(!destination.exists());
    assert_eq!(fs::read(fixture.game.join("DBGHELP.dll")).unwrap(), panacea);
    fixture.assert_original();
}

#[test]
fn missing_root_bar_that_needs_an_existing_entry_fails_closed() {
    let fixture = Fixture::new();
    let plan = PatchPlan::new(
        fixture.id,
        vec![archive_operation(
            "new/root.bar",
            ArchiveEntrySelector::Position(0),
            b"replacement",
        )],
    )
    .unwrap();
    let (native, overlays) = fixture
        .adapter()
        .partition_panacea_overlays(&plan, false, false, &mut |_| true)
        .unwrap();
    assert_eq!(native.operations(), plan.operations());
    assert!(overlays.is_empty());
    assert!(matches!(
        fixture.adapter().validate_plan(&native, &mut |_| true),
        Err(Error::Missing(_))
    ));
    fixture.assert_original();
}

fn assert_loader_restored(f: &Fixture) {
    f.assert_original();
    assert_eq!(
        fs::read(f.game.join("DBGHELP.dll")).unwrap(),
        b"original opaque loader"
    );
    assert_eq!(
        fs::read(f.game.join("LuaBackend.toml")).unwrap(),
        b"original opaque configuration"
    );
    assert_eq!(
        fs::read(f.game.join("scripts/unrelated.lua")).unwrap(),
        b"do not run or change"
    );
    assert!(!f.game.join(lua_backend::SCRIPT_DIR).exists());
}

#[test]
fn loader_backups_survive_reopen_and_profile_switches_without_adopting_our_runtime() {
    let f = Fixture::new();
    let reviewed = existing_loader(&f);
    assert_eq!(
        reviewed.replacement_files(),
        ["DBGHELP.dll", "LuaBackend.toml"]
    );
    for _ in 0..2 {
        let built = prepare_loader(&f, &reviewed);
        let id = built
            .install(&mut |_| true, &mut |_| InstallControl::Continue)
            .unwrap();
        drop(built);
        let mut installer = FileInstaller::open_existing(&f.game).unwrap().unwrap();
        installer
            .verify_committed(id, &mut |_| InstallControl::Continue)
            .unwrap();
        let journal = installer
            .transactions()
            .unwrap()
            .into_iter()
            .find(|j| j.id == id)
            .unwrap();
        let managed: Vec<_> = journal
            .entries
            .into_iter()
            .map(|e| {
                (
                    e.destination.as_path().to_string_lossy().into_owned(),
                    e.original_digest,
                )
            })
            .collect();
        assert_eq!(
            lua_backend::inspect_installation(&f.game, &managed, GAME, true, &[], &mut |_| true,)
                .unwrap(),
            reviewed
        );
        installer
            .rollback(id, &mut |_| InstallControl::Continue)
            .unwrap();
        drop(installer);
        assert_loader_restored(&f);
    }
}

#[test]
fn loader_replacement_cancellation_and_interruption_restore_originals_and_allow_retry() {
    // Two containers and three runtime files; exercise both sides of every replacement.
    for crash in [false, true] {
        for after in [false, true] {
            for stop in 1..=5 {
                let f = Fixture::new();
                let reviewed = existing_loader(&f);
                let built = prepare_loader(&f, &reviewed);
                let mut seen = 0;
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    built.install(&mut |_| true, &mut |event| {
                        if matches!(
                            (&event, after),
                            (InstallEvent::BeforeReplace(_), false)
                                | (InstallEvent::AfterReplace(_), true)
                        ) {
                            seen += 1;
                            if seen == stop {
                                assert!(!crash, "simulated process interruption");
                                return InstallControl::Cancel;
                            }
                        }
                        InstallControl::Continue
                    })
                }));
                assert!(result.is_err() || result.unwrap().is_err());
                drop(built);
                let mut installer = FileInstaller::open_existing(&f.game).unwrap().unwrap();
                installer
                    .recover(&mut |_| InstallControl::Continue)
                    .unwrap();
                drop(installer);
                assert_loader_restored(&f);
                let retry = prepare_loader(&f, &reviewed);
                let id = retry
                    .install(&mut |_| true, &mut |_| InstallControl::Continue)
                    .unwrap();
                FileInstaller::open_existing(&f.game)
                    .unwrap()
                    .unwrap()
                    .rollback(id, &mut |_| InstallControl::Continue)
                    .unwrap();
                assert_loader_restored(&f);
            }
        }
    }
}

#[test]
fn loader_changed_after_review_or_staging_is_never_overwritten() {
    for after_staging in [false, true] {
        let f = Fixture::new();
        let reviewed = existing_loader(&f);
        let built = after_staging.then(|| prepare_loader(&f, &reviewed));
        fs::write(f.game.join("DBGHELP.dll"), b"changed by another program").unwrap();
        if let Some(built) = built {
            assert!(
                built
                    .install(&mut |_| true, &mut |_| InstallControl::Continue)
                    .is_err()
            );
        } else {
            assert!(
                f.adapter()
                    .prepare(
                        &f.plan(None),
                        &Provider(b"replacement voice"),
                        &f.stage,
                        &mut |_| true
                    )
                    .unwrap()
                    .with_lua_backend(
                        lua_backend::BackendFiles::synthetic(&f.game),
                        &reviewed,
                        &mut |_| true
                    )
                    .is_err()
            );
        }
        assert_eq!(
            fs::read(f.game.join("DBGHELP.dll")).unwrap(),
            b"changed by another program"
        );
        f.assert_original();
    }
}

#[test]
fn unsupported_loader_or_unknown_owned_scripts_are_not_adopted() {
    for name in [
        "DINPUT8.dll",
        "lua54.dll",
        ".moogle-lua-kh1/foreign.lua",
        ".moogle-lua-kh1/profile.lua",
    ] {
        let f = Fixture::new();
        fs::create_dir_all(f.game.join(".moogle-lua-kh1")).unwrap();
        fs::write(f.game.join(name), b"existing content").unwrap();
        assert!(
            lua_backend::inspect_installation(&f.game, &[], GAME, true, &[], &mut |_| true)
                .is_err()
        );
        assert_eq!(fs::read(f.game.join(name)).unwrap(), b"existing content");
    }
}

#[test]
fn another_loader_appearing_after_staging_blocks_commit() {
    let f = Fixture::new();
    let reviewed = existing_loader(&f);
    let built = prepare_loader(&f, &reviewed);
    fs::write(f.game.join("DINPUT8.dll"), b"another installer").unwrap();
    assert!(
        built
            .install(&mut |_| true, &mut |_| InstallControl::Continue)
            .is_err()
    );
    assert_loader_restored(&f);
    assert!(FileInstaller::open_existing(&f.game).unwrap().is_none());
}

#[test]
fn all_targets_are_resolved_before_writes_and_no_partial_lua_install_is_allowed() {
    let f = Fixture::new();
    let a = f.adapter();
    for extra in [
        "scripts/mod.lua",
        "dll/mod.dll",
        "missing-base.ard",
        "remastered/missing.ard/voice.bin",
        "remastered/room0.ard/missing.bin",
    ] {
        assert!(
            a.prepare(
                &f.plan(Some(extra)),
                &Provider(b"replacement voice"),
                &f.stage,
                &mut |_| true
            )
            .is_err()
        );
        f.assert_original();
        assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
    }
    assert!(!f.game.join(".moogle-workshop-transactions").exists());
}

#[test]
fn cancellation_at_every_prepare_event_removes_staging_and_preserves_originals() {
    let f = Fixture::new();
    let a = f.adapter();
    let plan = f.plan(None);
    let mut count = 0;
    drop(
        a.prepare(
            &plan,
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| {
                count += 1;
                true
            },
        )
        .unwrap(),
    );
    for stop in 0..count {
        let mut calls = 0;
        assert!(
            a.prepare(
                &plan,
                &Provider(b"replacement voice"),
                &f.stage,
                &mut |_| {
                    let result = calls != stop;
                    calls += 1;
                    result
                }
            )
            .is_err(),
            "cancel {stop}"
        );
        assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
        f.assert_original();
    }
}

#[test]
fn transaction_cancellation_restores_the_package_pair() {
    let f = Fixture::new();
    let prepared = f
        .adapter()
        .prepare(
            &f.plan(None),
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true,
        )
        .unwrap();
    let result = prepared.install(&mut |_| true, &mut |event| {
        if event == InstallEvent::AfterReplace(0) {
            InstallControl::Cancel
        } else {
            InstallControl::Continue
        }
    });
    assert!(matches!(
        result,
        Err(Error::Install(InstallError::Cancelled))
    ));
    f.assert_original();
}

#[test]
fn interrupted_pair_commit_recovers_both_files_after_reopen() {
    let f = Fixture::new();
    let prepared = f
        .adapter()
        .prepare(
            &f.plan(None),
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true,
        )
        .unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        prepared.install(&mut |_| true, &mut |event| {
            if event == InstallEvent::AfterReplace(0) {
                panic!("simulated interruption between PKG and HED");
            }
            InstallControl::Continue
        })
    }));
    assert!(result.is_err());
    drop(prepared);
    let mut installer = FileInstaller::open(&f.game, f.id).unwrap();
    installer
        .recover(&mut |_| InstallControl::Continue)
        .unwrap();
    f.assert_original();
}

#[test]
fn modified_inputs_and_staged_output_are_rejected() {
    let f = Fixture::new();
    let a = f.adapter();
    let p = f.plan(None);
    assert!(
        a.prepare(&p, &Provider(b"bad data"), &f.stage, &mut |_| true)
            .is_err()
    );
    assert_eq!(fs::read_dir(&f.stage).unwrap().count(), 0);
    let prepared = a
        .prepare(&p, &Provider(b"replacement voice"), &f.stage, &mut |_| true)
        .unwrap();
    let path = prepared
        .build
        .staging_root
        .join(prepared.build.changes[0].staged_path.as_path());
    fs::write(&path, b"tamper").unwrap();
    assert!(
        prepared
            .install(&mut |_| true, &mut |_| InstallControl::Continue)
            .is_err()
    );
    f.assert_original();
    drop(prepared);
    fs::write(&a.executable, b"changed executable").unwrap();
    assert!(
        a.prepare(&p, &Provider(b"replacement voice"), &f.stage, &mut |_| true)
            .is_err()
    );
}

#[test]
fn wrong_identity_language_aliases_and_staging_inside_game_fail_closed() {
    let f = Fixture::new();
    let a = f.adapter();
    assert!(Kh1PcAdapter::open(&f.game, "../dt", f.id, &mut |_| true).is_err());
    assert!(Kh1PcAdapter::open(&f.game, "en", f.id, &mut |_| true).is_err());
    assert!(
        a.prepare(
            &PatchPlan::new(InstallationId::new(), f.plan(None).operations().to_vec()).unwrap(),
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true
        )
        .is_err()
    );
    assert!(
        a.prepare(
            &f.plan(None),
            &Provider(b"replacement voice"),
            &f.game.join("Image"),
            &mut |_| true
        )
        .is_err()
    );
    let (h, p) = fixture_pair("room0.ard");
    fs::write(f.game.join("Image/dt/kh1_second.hed"), h).unwrap();
    fs::write(f.game.join("Image/dt/kh1_second.pkg"), p).unwrap();
    assert!(matches!(
        f.adapter().prepare(
            &f.plan(None),
            &Provider(b"replacement voice"),
            &f.stage,
            &mut |_| true
        ),
        Err(Error::Missing(_))
    ));
    assert_eq!(fs::read_dir(f.temp.path()).unwrap().count(), 2);
}

#[test]
fn highest_precedence_operation_is_the_only_payload_requested() {
    let f = Fixture::new();
    let plan = PatchPlan::new(
        f.id,
        vec![
            operation("remastered/room0.ard/voice.bin", b"old"),
            operation("remastered/room0.ard/voice.bin", b"replacement voice"),
        ],
    )
    .unwrap();
    assert!(
        f.adapter()
            .prepare(
                &plan,
                &Provider(b"replacement voice"),
                &f.stage,
                &mut |_| true
            )
            .is_ok()
    );
}

struct RecomFixture {
    _temp: TempDir,
    game: PathBuf,
    stage: PathBuf,
    id: InstallationId,
    original: (Vec<u8>, Vec<u8>),
}

impl RecomFixture {
    fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("game");
        let stage = temp.path().join("stage");
        fs::create_dir_all(game.join("Image/dt")).unwrap();
        fs::create_dir(&stage).unwrap();
        for name in [
            "KINGDOM HEARTS Re_Chain of Memories.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX.exe",
        ] {
            fs::write(game.join(name), fake_pe()).unwrap();
        }
        let original = fixture_pair("recom_room0.ard");
        fs::write(game.join("Image/dt/Recom.hed"), &original.0).unwrap();
        fs::write(game.join("Image/dt/Recom.pkg"), &original.1).unwrap();
        Self {
            _temp: temp,
            game,
            stage,
            id: InstallationId::new(),
            original,
        }
    }

    fn adapter(&self) -> RecomPcAdapter {
        RecomPcAdapter::open(&self.game, "dt", self.id, &mut |_| true).unwrap()
    }

    fn plan(&self) -> PatchPlan {
        PatchPlan::new(
            self.id,
            vec![operation(
                "remastered/recom_room0.ard/voice.bin",
                b"replacement voice",
            )],
        )
        .unwrap()
    }
}

#[test]
fn recom_single_pair_is_staged_installed_and_rolled_back_exactly() {
    let fixture = RecomFixture::new();
    let adapter = fixture.adapter();
    assert_eq!(adapter.packages().len(), 1);
    assert!(
        adapter
            .fingerprint()
            .starts_with("kh-re-chain-of-memories-pc-observed-")
    );
    let prepared = adapter
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement voice"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(prepared.build().changes.len(), 2);
    assert!(prepared.build().changes.iter().all(|change| {
        change
            .destination
            .as_path()
            .to_string_lossy()
            .contains("Recom")
    }));
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(prepared);
    let mut installer = FileInstaller::open(&fixture.game, fixture.id).unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/Recom.hed")).unwrap(),
        fixture.original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/Recom.pkg")).unwrap(),
        fixture.original.1
    );
}

struct DddFixture {
    _temp: TempDir,
    game: PathBuf,
    stage: PathBuf,
    id: InstallationId,
    original: (Vec<u8>, Vec<u8>),
}

impl DddFixture {
    fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("game");
        let stage = temp.path().join("stage");
        fs::create_dir_all(game.join("Image/dt")).unwrap();
        fs::create_dir(&stage).unwrap();
        for name in [
            "KINGDOM HEARTS Dream Drop Distance.exe",
            "KINGDOM HEARTS HD 2.8 Final Chapter Prologue.exe",
        ] {
            fs::write(game.join(name), fake_pe()).unwrap();
        }
        let mut original = None;
        for (index, name) in DDD_PACKAGES.iter().enumerate() {
            let pair = fixture_pair(&format!("ddd_room{index}.ard"));
            if index == 0 {
                original = Some(pair.clone());
            }
            fs::write(game.join(format!("Image/dt/{name}.hed")), &pair.0).unwrap();
            fs::write(game.join(format!("Image/dt/{name}.pkg")), &pair.1).unwrap();
        }
        Self {
            _temp: temp,
            game,
            stage,
            id: InstallationId::new(),
            original: original.unwrap(),
        }
    }

    fn adapter(&self) -> DddPcAdapter {
        DddPcAdapter::open(&self.game, "dt", self.id, &mut |_| true).unwrap()
    }

    fn plan(&self) -> PatchPlan {
        PatchPlan::new(
            self.id,
            vec![operation(
                "remastered/ddd_room0.ard/voice.bin",
                b"replacement voice",
            )],
        )
        .unwrap()
    }
}

#[test]
fn ddd_four_pairs_are_staged_installed_and_rolled_back_exactly() {
    let fixture = DddFixture::new();
    let adapter = fixture.adapter();
    assert_eq!(adapter.packages().len(), 4);
    assert!(
        adapter
            .fingerprint()
            .starts_with("kh-dream-drop-distance-hd-pc-observed-")
    );
    let prepared = adapter
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement voice"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(prepared.build().changes.len(), 2);
    assert!(prepared.build().changes.iter().all(|change| {
        change
            .destination
            .as_path()
            .to_string_lossy()
            .contains("kh3d_first")
    }));
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(prepared);
    let mut installer = FileInstaller::open(&fixture.game, fixture.id).unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh3d_first.hed")).unwrap(),
        fixture.original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh3d_first.pkg")).unwrap(),
        fixture.original.1
    );
}

struct Kh2Fixture {
    _temp: TempDir,
    game: PathBuf,
    stage: PathBuf,
    id: InstallationId,
}

impl Kh2Fixture {
    fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("game");
        let stage = temp.path().join("stage");
        fs::create_dir_all(game.join("Image/dt")).unwrap();
        fs::create_dir(&stage).unwrap();
        for name in [
            "KINGDOM HEARTS II FINAL MIX.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX.exe",
        ] {
            fs::write(game.join(name), fake_pe()).unwrap();
        }
        for (index, name) in KH2_PACKAGES.iter().enumerate() {
            let (hed, pkg) = fixture_pair(&format!("kh2_room{index}.ard"));
            fs::write(game.join(format!("Image/dt/{name}.hed")), hed).unwrap();
            fs::write(game.join(format!("Image/dt/{name}.pkg")), pkg).unwrap();
        }
        Self {
            _temp: temp,
            game,
            stage,
            id: InstallationId::new(),
        }
    }

    fn adapter(&self) -> Kh2PcAdapter {
        Kh2PcAdapter::open(&self.game, "dt", self.id, &mut |_| true).unwrap()
    }

    fn plan(&self) -> PatchPlan {
        PatchPlan::new(
            self.id,
            vec![operation(
                "remastered/kh2_room0.ard/voice.bin",
                b"replacement voice",
            )],
        )
        .unwrap()
    }

    fn assert_original(&self) {
        for (index, name) in KH2_PACKAGES.iter().enumerate() {
            let (hed, pkg) = fixture_pair(&format!("kh2_room{index}.ard"));
            assert_eq!(
                fs::read(self.game.join(format!("Image/dt/{name}.hed"))).unwrap(),
                hed
            );
            assert_eq!(
                fs::read(self.game.join(format!("Image/dt/{name}.pkg"))).unwrap(),
                pkg
            );
        }
    }
}

#[test]
fn kh2_reads_six_pairs_installs_one_pair_and_restores_exact_originals() {
    let fixture = Kh2Fixture::new();
    let adapter = fixture.adapter();
    assert_eq!(adapter.packages().len(), 6);
    assert!(
        adapter
            .fingerprint()
            .starts_with("kh2-final-mix-pc-observed-")
    );
    let prepared = adapter
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement voice"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(prepared.build().changes.len(), 2);
    assert!(prepared.build().changes.iter().all(|change| {
        change
            .destination
            .as_path()
            .to_string_lossy()
            .contains("kh2_first")
    }));
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(prepared);
    let mut installer = FileInstaller::open(&fixture.game, fixture.id).unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    fixture.assert_original();
}

struct BbsFixture {
    _temp: TempDir,
    game: PathBuf,
    stage: PathBuf,
    id: InstallationId,
    original: (Vec<u8>, Vec<u8>),
}

impl BbsFixture {
    fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("game");
        let stage = temp.path().join("stage");
        fs::create_dir_all(game.join("Image/dt")).unwrap();
        fs::create_dir(&stage).unwrap();
        for name in [
            "KINGDOM HEARTS Birth by Sleep FINAL MIX.exe",
            "KINGDOM HEARTS HD 1.5+2.5 ReMIX.exe",
        ] {
            fs::write(game.join(name), fake_pe()).unwrap();
        }
        let arc = bbs_arc_fixture(&[("first.bin", b"old"), ("keep.dat", b"keep")]);
        let original = plaintext_pair_with_bar("bbs_room0.arc", &arc);
        for (index, name) in BBS_PACKAGES.iter().enumerate() {
            let pair = if index == 0 {
                original.clone()
            } else {
                fixture_pair(&format!("bbs_room{index}.arc"))
            };
            fs::write(game.join(format!("Image/dt/{name}.hed")), pair.0).unwrap();
            fs::write(game.join(format!("Image/dt/{name}.pkg")), pair.1).unwrap();
        }
        Self {
            _temp: temp,
            game,
            stage,
            id: InstallationId::new(),
            original,
        }
    }

    fn adapter(&self) -> BbsPcAdapter {
        BbsPcAdapter::open(&self.game, "dt", self.id, &mut |_| true).unwrap()
    }

    fn plan(&self) -> PatchPlan {
        let replacement = b"replacement";
        let content = ContentRef {
            package: ModId::new("test.bbs-arc").unwrap(),
            path: VirtualPath::new("content/replacement.bin").unwrap(),
            size: replacement.len() as u64,
            digest: Digest::new(Sha256::digest(replacement).into()),
        };
        PatchPlan::new(
            self.id,
            vec![PatchOperation {
                source_mod: content.package.clone(),
                target: AssetTarget::PartitionedPath {
                    partition: AssetPartition::new("bbs_first").unwrap(),
                    path: VirtualPath::new("bbs_room0.arc").unwrap(),
                },
                action: PatchAction::Transform(ArchiveRecipe {
                    format: ArchiveFormat::BbsArc,
                    entries: vec![ArchiveEntryRecipe {
                        selector: ArchiveEntrySelector::Name("first.bin".into()),
                        action: ArchiveEntryAction::Replace(content),
                    }],
                }),
            }],
        )
        .unwrap()
    }
}

#[test]
fn bbs_arc_is_staged_installed_verified_and_rolled_back() {
    let fixture = BbsFixture::new();
    let adapter = fixture.adapter();
    assert_eq!(adapter.packages().len(), 4);
    assert!(
        adapter
            .fingerprint()
            .starts_with("kh-birth-by-sleep-final-mix-pc-observed-")
    );
    let prepared = adapter
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(prepared.build().changes.len(), 2);
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(prepared);

    let hed = fs::read(fixture.game.join("Image/dt/bbs_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/bbs_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_decoded_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    assert_eq!(
        moogle_formats_bbs_arc::read_entry_bounded(
            &mut Cursor::new(&rebuilt),
            rebuilt.len() as u64,
            "first.bin",
            64,
            &|| false,
        )
        .unwrap(),
        b"replacement"
    );
    assert_eq!(
        moogle_formats_bbs_arc::read_entry_bounded(
            &mut Cursor::new(&rebuilt),
            rebuilt.len() as u64,
            "keep.dat",
            64,
            &|| false,
        )
        .unwrap(),
        b"keep"
    );
    drop(pkg);

    let mut installer = FileInstaller::open(&fixture.game, fixture.id).unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/bbs_first.hed")).unwrap(),
        fixture.original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/bbs_first.pkg")).unwrap(),
        fixture.original.1
    );
}

#[test]
fn bbs_lua_and_arc_share_one_recoverable_transaction() {
    let fixture = BbsFixture::new();
    let prepared = fixture
        .adapter()
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    let prepared = prepared
        .with_lua_backend(
            lua_backend::BackendFiles::synthetic_for(&fixture.game, BBS_GAME),
            &lua_backend::inspect_installation(
                &fixture.game,
                &[],
                BBS_GAME,
                true,
                &[],
                &mut |_| true,
            )
            .unwrap(),
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(prepared.build().changes.len(), 5);
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    drop(prepared);

    let config: toml::Table =
        toml::from_str(&fs::read_to_string(fixture.game.join("LuaBackend.toml")).unwrap()).unwrap();
    assert!(!config["bbs"]["scripts"].as_array().unwrap().is_empty());
    for game in ["kh1", "kh2", "recom", "kh3d"] {
        assert!(config[game]["scripts"].as_array().unwrap().is_empty());
    }

    let mut installer = FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    for name in lua_backend::OWNED_FILES {
        assert!(!fixture.game.join(name).exists());
    }
    assert!(!fixture.game.join(lua_backend::SCRIPT_DIR).exists());
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/bbs_first.hed")).unwrap(),
        fixture.original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/bbs_first.pkg")).unwrap(),
        fixture.original.1
    );
}

#[test]
fn kh2_complete_base_asset_is_staged_installed_and_rolled_back() {
    let fixture = Kh2Fixture::new();
    let plan = PatchPlan::new(
        fixture.id,
        vec![operation("kh2_room0.ard", b"replacement voice")],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(
            &plan,
            &Provider(b"replacement voice"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    assert_eq!(index.entries()[0].original_size, 17);
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    assert_eq!(bundle.base_stored_size, 32);
    pkg.seek(SeekFrom::Start(bundle.base_offset)).unwrap();
    let mut actual = [0; 17];
    pkg.read_exact(&mut actual).unwrap();
    assert_eq!(&actual, b"replacement voice");
    drop(pkg);
    drop(prepared);

    let mut installer = FileInstaller::open(&fixture.game, fixture.id).unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    fixture.assert_original();
}

#[test]
fn kh2_treasure_list_patch_is_installed_and_rolled_back_exactly() {
    const YAML: &[u8] = b"2:\n  ItemId: 347\n  EventId: 4660\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &treasure_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![treasure_patch_operation("kh2_room0.ard", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"trsr",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(&table[6..8], &347_u16.to_le_bytes());
    assert_eq!(&table[12..14], &4660_u16.to_le_bytes());
    drop(pkg);
    drop(prepared);

    let mut installer = FileInstaller::open(&fixture.game, fixture.id).unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_command_patch_is_installed_and_rolled_back_exactly() {
    const YAML: &[u8] =
        b"- Id: 1\n  MessageId: 4660\n  Flags: Cursor, InBattleOnly\n- Id: 2\n  Execute: 9\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &command_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![command_patch_operation("03system.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"cmd\0",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(table[4..8].try_into().unwrap()), 2);
    assert_eq!(i32::from_le_bytes(table[16..20].try_into().unwrap()), 4660);
    assert_eq!(
        u32::from_le_bytes(table[20..24].try_into().unwrap()),
        0x1_0001
    );
    assert_eq!(table[55], 0xA5);
    assert_eq!(u16::from_le_bytes(table[56..58].try_into().unwrap()), 2);
    assert_eq!(u16::from_le_bytes(table[58..60].try_into().unwrap()), 9);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn command_patch_rejects_wrong_target_or_selector_before_staging() {
    const YAML: &[u8] = b"- { Id: 1, Execute: 9 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        command_patch_operation("system.bin", YAML),
        command_patch_operation("03system.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("03system.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"trsr",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_skeleton_patch_is_installed_and_rolled_back_exactly() {
    const YAML: &[u8] =
        b"- { CharacterId: 1, Bone2: 99 }\n- { CharacterId: 2, Bone1: 10, Bone2: 20 }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &skeleton_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![skeleton_patch_operation("03system.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"sklt",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(table[4..8].try_into().unwrap()), 2);
    assert_eq!(u32::from_le_bytes(table[8..12].try_into().unwrap()), 1);
    assert_eq!(u16::from_le_bytes(table[12..14].try_into().unwrap()), 178);
    assert_eq!(u16::from_le_bytes(table[14..16].try_into().unwrap()), 99);
    assert_eq!(u32::from_le_bytes(table[16..20].try_into().unwrap()), 2);
    assert_eq!(u16::from_le_bytes(table[20..22].try_into().unwrap()), 10);
    assert_eq!(u16::from_le_bytes(table[22..24].try_into().unwrap()), 20);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn skeleton_patch_rejects_wrong_target_or_selector_before_staging() {
    const YAML: &[u8] = b"- { CharacterId: 1, Bone1: 2 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        skeleton_patch_operation("system.bin", YAML),
        skeleton_patch_operation("03system.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("03system.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"cmd\0",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_form_level_patches_compose_install_and_roll_back_exactly() {
    const LOWER: &[u8] = b"Valor:\n- FormId: 1\n  FormLevel: 1\n  GrowthAbilityLevel: 2\n  Ability: 500\n  Experience: 600\n";
    const HIGHER: &[u8] = b"Valor:\n- FormId: 1\n  FormLevel: 1\n  Ability: 700\n";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/fmlv-lower.yml", LOWER),
        ("content/fmlv-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &form_level_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            form_level_patch_operation_from(
                "00battle.bin",
                "test.form-level-lower",
                "content/fmlv-lower.yml",
                LOWER,
            ),
            form_level_patch_operation_from(
                "00battle.bin",
                "test.form-level-higher",
                "content/fmlv-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"fmlv",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table[9], 0x23);
    assert_eq!(u16::from_le_bytes(table[10..12].try_into().unwrap()), 700);
    assert_eq!(i32::from_le_bytes(table[12..16].try_into().unwrap()), 600);
    assert_eq!(&table[16..24], &form_level_table_fixture()[16..24]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn form_level_patch_rejects_wrong_routes_or_invalid_yaml_before_staging() {
    const YAML: &[u8] = b"Valor: [{ FormId: 1, FormLevel: 1, Ability: 700 }]";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        form_level_patch_operation_from(
            "03system.bin",
            "test.form-level-target",
            "content/fmlv.yml",
            YAML,
        ),
        form_level_patch_operation_from(
            "00battle.bin",
            "test.form-level-selector",
            "content/fmlv.yml",
            YAML,
        ),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"lvup",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("00battle.bin", &form_level_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    const INVALID: &[u8] = b"Final: [{ FormId: 4, FormLevel: 1, Ability: 1 }]";
    let plan = PatchPlan::new(
        fixture.id,
        vec![form_level_patch_operation_from(
            "00battle.bin",
            "test.form-level-invalid",
            "content/invalid.yml",
            INVALID,
        )],
    )
    .unwrap();
    assert!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(INVALID), &fixture.stage, &mut |_| true)
            .is_err()
    );
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_level_params_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- Level: 2\n  HpMultiplier: 150\n  Strength: 45\n  Experience: 3212\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &level_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![level_params_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"lvpm",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u16::from_le_bytes(table[24..26].try_into().unwrap()), 150);
    assert_eq!(u16::from_le_bytes(table[26..28].try_into().unwrap()), 45);
    assert_eq!(u16::from_le_bytes(table[34..36].try_into().unwrap()), 3212);
    assert_eq!(&table[28..34], &level_params_table_fixture()[28..34]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn level_params_patch_rejects_wrong_routes_before_staging() {
    const YAML: &[u8] = b"- { Level: 2, Strength: 45 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        level_params_patch_operation("03system.bin", YAML),
        level_params_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"fmlv",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_level_up_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"Sora:\n  2:\n    Character: Sora\n    Level: 2\n    Exp: 100\n    Strength: 7\n    SwordAbility: 577\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &level_up_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![level_up_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"lvup",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    const SORA_LEVEL_TWO: usize = 64 + 4;
    assert_eq!(
        i32::from_le_bytes(
            table[SORA_LEVEL_TWO..SORA_LEVEL_TWO + 4]
                .try_into()
                .unwrap()
        ),
        100
    );
    assert_eq!(table[SORA_LEVEL_TWO + 4], 7);
    assert_eq!(
        u16::from_le_bytes(
            table[SORA_LEVEL_TWO + 8..SORA_LEVEL_TWO + 10]
                .try_into()
                .unwrap()
        ),
        577
    );
    assert_eq!(
        &table[SORA_LEVEL_TWO + 5..SORA_LEVEL_TWO + 8],
        &level_up_table_fixture()[SORA_LEVEL_TWO + 5..SORA_LEVEL_TWO + 8]
    );
    assert_eq!(
        &table[SORA_LEVEL_TWO + 10..SORA_LEVEL_TWO + 16],
        &level_up_table_fixture()[SORA_LEVEL_TWO + 10..SORA_LEVEL_TWO + 16]
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_level_up_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"Sora: { 2: { Exp: 100, Strength: 7 } }";
    const HIGHER: &[u8] = b"Sora: { 2: { Exp: 200 } }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/lvup-lower.yml", LOWER),
        ("content/lvup-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &level_up_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            level_up_patch_operation_from(
                "00battle.bin",
                "test.level-up-lower",
                "content/lvup-lower.yml",
                LOWER,
            ),
            level_up_patch_operation_from(
                "00battle.bin",
                "test.level-up-higher",
                "content/lvup-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"lvup",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    const SORA_LEVEL_TWO: usize = 64 + 4;
    assert_eq!(
        i32::from_le_bytes(
            table[SORA_LEVEL_TWO..SORA_LEVEL_TWO + 4]
                .try_into()
                .unwrap()
        ),
        200
    );
    assert_eq!(table[SORA_LEVEL_TWO + 4], 7);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn level_up_patch_rejects_wrong_routes_before_staging() {
    const YAML: &[u8] = b"Sora: { 2: { Exp: 100 } }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        level_up_patch_operation("03system.bin", YAML),
        level_up_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"lvpm",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_bonus_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"2: { Sora: { HpIncrease: 30, BonusItem1: 99 } }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &bonus_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![bonus_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"bons",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table[10], 30);
    assert_eq!(u16::from_le_bytes(table[16..18].try_into().unwrap()), 99);
    assert_eq!(&table[11..16], &bonus_table_fixture()[11..16]);
    assert_eq!(&table[18..], &bonus_table_fixture()[18..]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_bonus_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"2: { Sora: { HpIncrease: 30, MpIncrease: 31 } }";
    const HIGHER: &[u8] = b"2: { Sora: { HpIncrease: 40 } }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/bons-lower.yml", LOWER),
        ("content/bons-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &bonus_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            bonus_patch_operation_from(
                "00battle.bin",
                "test.bonus-lower",
                "content/bons-lower.yml",
                LOWER,
            ),
            bonus_patch_operation_from(
                "00battle.bin",
                "test.bonus-higher",
                "content/bons-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"bons",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table[10], 40);
    assert_eq!(table[11], 31);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn bonus_patch_rejects_wrong_routes_before_staging() {
    const YAML: &[u8] = b"2: { Sora: { HpIncrease: 30 } }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        bonus_patch_operation("03system.bin", YAML),
        bonus_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"lvup",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_prize_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- { Id: 1, BigHpOrbs: 20, Item2: 999 }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &prize_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![prize_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"przt",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table[11], 20);
    assert_eq!(u16::from_le_bytes(table[24..26].try_into().unwrap()), 999);
    assert_eq!(table[19], 0xaa);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_prize_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"- { Id: 1, BigHpOrbs: 20, SmallHpOrbs: 21 }";
    const HIGHER: &[u8] = b"- { Id: 1, BigHpOrbs: 30 }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/przt-lower.yml", LOWER),
        ("content/przt-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &prize_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            prize_patch_operation_from(
                "00battle.bin",
                "test.prize-lower",
                "content/przt-lower.yml",
                LOWER,
            ),
            prize_patch_operation_from(
                "00battle.bin",
                "test.prize-higher",
                "content/przt-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"przt",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table[11], 30);
    assert_eq!(table[10], 21);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn prize_patch_rejects_wrong_routes_before_staging() {
    const YAML: &[u8] = b"- { Id: 1, BigHpOrbs: 20 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        prize_patch_operation("03system.bin", YAML),
        prize_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"bons",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_battle_level_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- { Id: 0, ProgressFlag: 4660, TwilightTown: 99 }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &battle_level_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![battle_level_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"btlv",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(i32::from_le_bytes(table[12..16].try_into().unwrap()), 4660);
    assert_eq!(table[18], 99);
    assert_eq!(&table[35..40], &[0xaa, 0xbb, 0xcc, 0xdd, 0xee]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_battle_level_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"- { Id: 0, TwilightTown: 20, Agrabah: 21 }";
    const HIGHER: &[u8] = b"- { Id: 0, TwilightTown: 30 }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/btlv-lower.yml", LOWER),
        ("content/btlv-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &battle_level_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            battle_level_patch_operation_from(
                "00battle.bin",
                "test.battle-level-lower",
                "content/btlv-lower.yml",
                LOWER,
            ),
            battle_level_patch_operation_from(
                "00battle.bin",
                "test.battle-level-higher",
                "content/btlv-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"btlv",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table[18], 30);
    assert_eq!(table[23], 21);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn battle_level_patch_rejects_wrong_routes_before_staging() {
    const YAML: &[u8] = b"- { Id: 0, TwilightTown: 20 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        battle_level_patch_operation("03system.bin", YAML),
        battle_level_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"przt",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_magic_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- { Id: 0, Level: 1, World: 10, Command: 99, VoiceSelf: -1 }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &magic_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![magic_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"magc",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u16::from_le_bytes(table[102..104].try_into().unwrap()), 99);
    assert_eq!(table[118], 255);
    assert_eq!(u16::from_le_bytes(table[46..48].try_into().unwrap()), 20);
    assert_eq!(table[67], 0xbb);
    assert_eq!(table[119], 0xbb);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_magic_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"- { Id: 0, Level: 1, World: 10, Item: 21, Command: 22 }";
    const HIGHER: &[u8] = b"- { Id: 0, Level: 1, World: 10, Command: 30 }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/magc-lower.yml", LOWER),
        ("content/magc-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &magic_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            magic_patch_operation_from(
                "00battle.bin",
                "test.magic-lower",
                "content/magc-lower.yml",
                LOWER,
            ),
            magic_patch_operation_from(
                "00battle.bin",
                "test.magic-higher",
                "content/magc-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"magc",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u16::from_le_bytes(table[100..102].try_into().unwrap()), 21);
    assert_eq!(u16::from_le_bytes(table[102..104].try_into().unwrap()), 30);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn magic_patch_rejects_wrong_routes_before_staging() {
    const YAML: &[u8] = b"- { Id: 0, Level: 1, World: 0, Command: 20 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        magic_patch_operation("03system.bin", YAML),
        magic_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"btlv",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_limit_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 10, Command: 999, Limit: 777 }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &limit_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![limit_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"limt",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u16::from_le_bytes(table[112..114].try_into().unwrap()), 999);
    assert_eq!(u16::from_le_bytes(table[114..116].try_into().unwrap()), 777);
    assert_eq!(u16::from_le_bytes(table[48..50].try_into().unwrap()), 200);
    assert_eq!(&table[117..136], &[0xbb; 19]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_limit_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 10, SpawnId: 101, Command: 202 }";
    const HIGHER: &[u8] =
        b"- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 10, Command: 303 }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/limt-lower.yml", LOWER),
        ("content/limt-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &limit_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            limit_patch_operation_from(
                "00battle.bin",
                "test.limit-lower",
                "content/limt-lower.yml",
                LOWER,
            ),
            limit_patch_operation_from(
                "00battle.bin",
                "test.limit-higher",
                "content/limt-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"limt",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(table[108..112].try_into().unwrap()), 101);
    assert_eq!(u16::from_le_bytes(table[112..114].try_into().unwrap()), 303);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn limit_patch_rejects_wrong_routes_before_staging() {
    const YAML: &[u8] =
        b"- { Id: 1, Character: Sora, Summon: None, Group: 0, World: 0, Command: 20 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        limit_patch_operation("03system.bin", YAML),
        limit_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"magc",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_voice_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- { Id: 26, CharacterId: 2, Priority: 99, Voices: [{ VsbIndex: 5, Weight: 100 }, { VsbIndex: -1, Weight: 0 }, { VsbIndex: -1, Weight: 0 }, { VsbIndex: -1, Weight: 0 }, { VsbIndex: 6, Weight: 5 }] }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &voice_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![voice_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"vtbl",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table[24], 99);
    assert_eq!(table[25], 0xbb);
    assert_eq!(&table[26..36], &[5, 100, 255, 0, 255, 0, 255, 0, 6, 5]);
    assert_eq!(&table[8..22], &voice_table_fixture()[8..22]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_voice_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"- { Id: 26, CharacterId: 2, Priority: 40, Reserved: 41 }";
    const HIGHER: &[u8] = b"- { Id: 26, CharacterId: 2, Priority: 50 }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/vtbl-lower.yml", LOWER),
        ("content/vtbl-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &voice_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            voice_patch_operation_from(
                "00battle.bin",
                "test.voice-lower",
                "content/vtbl-lower.yml",
                LOWER,
            ),
            voice_patch_operation_from(
                "00battle.bin",
                "test.voice-higher",
                "content/vtbl-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"vtbl",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table[24], 50);
    assert_eq!(table[25], 41);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn voice_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"- { Id: 26, CharacterId: 1, Priority: 2 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        voice_patch_operation("03system.bin", YAML),
        voice_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"limt",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("00battle.bin", &voice_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![voice_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_enemy_params_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- { Id: 2, Level: 0, Health: [900, 901], FireWeakness: 250 }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &enemy_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![enemy_params_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"enmp",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let offset = 8 + 92;
    assert_eq!(
        u16::from_le_bytes(table[offset + 2..offset + 4].try_into().unwrap()),
        0
    );
    assert_eq!(
        u16::from_le_bytes(table[offset + 4..offset + 6].try_into().unwrap()),
        900
    );
    assert_eq!(
        u16::from_le_bytes(table[offset + 6..offset + 8].try_into().unwrap()),
        901
    );
    assert_eq!(
        &table[offset + 8..offset + 68],
        &enemy_params_table_fixture()[offset + 8..offset + 68]
    );
    assert_eq!(
        u16::from_le_bytes(table[offset + 74..offset + 76].try_into().unwrap()),
        250
    );
    assert_eq!(&table[8..100], &enemy_params_table_fixture()[8..100]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_enemy_params_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"- { Id: 2, Level: 40, Prize: 41 }";
    const HIGHER: &[u8] = b"- { Id: 2, Level: 50 }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/enmp-lower.yml", LOWER),
        ("content/enmp-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &enemy_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            enemy_params_patch_operation_from(
                "00battle.bin",
                "test.enemy-lower",
                "content/enmp-lower.yml",
                LOWER,
            ),
            enemy_params_patch_operation_from(
                "00battle.bin",
                "test.enemy-higher",
                "content/enmp-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"enmp",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let offset = 8 + 92;
    assert_eq!(
        u16::from_le_bytes(table[offset + 2..offset + 4].try_into().unwrap()),
        50
    );
    assert_eq!(
        u16::from_le_bytes(table[offset + 88..offset + 90].try_into().unwrap()),
        41
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn enemy_params_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"- { Id: 1, Level: 2 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        enemy_params_patch_operation("03system.bin", YAML),
        enemy_params_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"vtbl",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("00battle.bin", &enemy_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![enemy_params_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_attack_params_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] =
        b"- { Id: 10, SubId: 3, Power: 900, Flags: 'BGHit, KillBoss', ReflectAngle: -5 }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &attack_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![attack_params_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"atkp",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let expected = moogle_formats_kh2_list::patch_attack_params_table(
        &attack_params_table_fixture(),
        YAML,
        &|| false,
    )
    .unwrap();
    assert_eq!(table, expected);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_attack_params_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"- { Id: 11, SubId: 4, Power: 111, Team: 12 }";
    const HIGHER: &[u8] = b"- { Id: 11, SubId: 4, Power: 222 }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/atkp-lower.yml", LOWER),
        ("content/atkp-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &attack_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            attack_params_patch_operation_from(
                "00battle.bin",
                "test.attack-lower",
                "content/atkp-lower.yml",
                LOWER,
            ),
            attack_params_patch_operation_from(
                "00battle.bin",
                "test.attack-higher",
                "content/atkp-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"atkp",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let offset = 8 + 48;
    assert_eq!(
        u16::from_le_bytes(table[offset + 6..offset + 8].try_into().unwrap()),
        222
    );
    assert_eq!(table[offset + 8], 12);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn attack_params_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"- { Id: 10, SubId: 3, Power: 4 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        attack_params_patch_operation("03system.bin", YAML),
        attack_params_patch_operation("00battle.bin", YAML),
    ] {
        if operation.target == AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap()) {
            let PatchAction::Transform(recipe) = &mut operation.action else {
                unreachable!();
            };
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"enmp",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("00battle.bin", &attack_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![attack_params_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_sound_info_patches_compose_install_and_roll_back_exactly() {
    const LOWER: &[u8] = b"- { Index: 1, Reverb: 111, Rate: 112 }";
    const HIGHER: &[u8] = b"- { Index: 1, Reverb: 222 }";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/sound-lower.yml", LOWER),
        ("content/sound-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("12soundinfo.bar", &sound_info_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            sound_info_patch_operation_from("test.sound-lower", "content/sound-lower.yml", LOWER),
            sound_info_patch_operation_from(
                "test.sound-higher",
                "content/sound-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"zz\0\0",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let offset = 4 + 24;
    assert_eq!(
        u16::from_le_bytes(table[offset..offset + 2].try_into().unwrap()),
        222
    );
    assert_eq!(
        u16::from_le_bytes(table[offset + 2..offset + 4].try_into().unwrap()),
        112
    );
    assert_eq!(
        &table[offset + 4..],
        &sound_info_table_fixture()[offset + 4..]
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn sound_info_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"- { Index: 0, Rate: 7 }";
    let fixture = Kh2Fixture::new();
    let mut wrong_target =
        sound_info_patch_operation_from("test.sound-target", "content/sound.yml", YAML);
    wrong_target.target = AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap());
    let mut wrong_selector =
        sound_info_patch_operation_from("test.sound-selector", "content/sound.yml", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_selector.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"xx\0\0",
    };
    let inner = sound_info_patch_operation_from("test.sound-nested", "content/sound.yml", YAML);
    let PatchAction::Transform(inner_recipe) = inner.action else {
        unreachable!();
    };
    let nested = PatchOperation {
        source_mod: inner.source_mod,
        target: inner.target,
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 1,
                    name: *b"nest",
                },
                action: ArchiveEntryAction::Transform(Box::new(inner_recipe)),
            }],
        }),
    };
    for operation in [wrong_target, wrong_selector, nested] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("12soundinfo.bar", &sound_info_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![sound_info_patch_operation_from(
            "test.sound-cancel",
            "content/sound.yml",
            YAML,
        )],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_went_patches_compose_install_and_roll_back_exactly() {
    const LOWER: &[u8] = b"Sora:\n  0: 111\n  1: 112\n";
    const HIGHER: &[u8] = b"Sora:\n  0: 222\n";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/went-lower.yml", LOWER),
        ("content/went-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &went_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            went_patch_operation_from("test.went-lower", "content/went-lower.yml", LOWER),
            went_patch_operation_from("test.went-higher", "content/went-higher.yml", HIGHER),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"went",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let expected = moogle_formats_kh2_list::patch_went_table(
        &moogle_formats_kh2_list::patch_went_table(&went_table_fixture(), LOWER, &|| false)
            .unwrap(),
        HIGHER,
        &|| false,
    )
    .unwrap();
    assert_eq!(table, expected);
    assert_eq!(u32::from_le_bytes(table[0..4].try_into().unwrap()), 70);
    assert_eq!(
        u32::from_le_bytes(table[69 * 4..70 * 4].try_into().unwrap()),
        70
    );
    assert_eq!(
        u32::from_le_bytes(table[70 * 4..71 * 4].try_into().unwrap()),
        3
    );
    assert_eq!(
        u32::from_le_bytes(table[71 * 4..72 * 4].try_into().unwrap()),
        222
    );
    assert_eq!(
        u32::from_le_bytes(table[72 * 4..73 * 4].try_into().unwrap()),
        112
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn went_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"Sora:\n  0: 7\n";
    let fixture = Kh2Fixture::new();
    let mut wrong_target = went_patch_operation_from("test.went-target", "content/went.yml", YAML);
    wrong_target.target = AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap());
    let mut wrong_selector =
        went_patch_operation_from("test.went-selector", "content/went.yml", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_selector.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"xxxx",
    };
    let inner = went_patch_operation_from("test.went-nested", "content/went.yml", YAML);
    let PatchAction::Transform(inner_recipe) = inner.action else {
        unreachable!();
    };
    let nested = PatchOperation {
        source_mod: inner.source_mod,
        target: inner.target,
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 1,
                    name: *b"nest",
                },
                action: ArchiveEntryAction::Transform(Box::new(inner_recipe)),
            }],
        }),
    };
    for operation in [wrong_target, wrong_selector, nested] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("03system.bin", &went_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![went_patch_operation_from(
            "test.went-cancel",
            "content/went.yml",
            YAML,
        )],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_member_patches_compose_install_and_roll_back_exactly() {
    const LOWER: &[u8] = b"MemberIndices:\n  - Index: 0\n    Player: 10\n    Friend1: 11\n    Friend2: 12\n    FriendWorld: 13\n";
    const HIGHER: &[u8] = b"MemberIndices:\n  - Index: 0\n    Player: 20\n    Friend1: 21\n    Friend2: 22\n    FriendWorld: 23\n";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/member-lower.yml", LOWER),
        ("content/member-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &member_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            member_patch_operation_from("test.member-lower", "content/member-lower.yml", LOWER),
            member_patch_operation_from("test.member-higher", "content/member-higher.yml", HIGHER),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"memt",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let expected = moogle_formats_kh2_list::patch_member_table(
        &moogle_formats_kh2_list::patch_member_table(&member_table_fixture(), LOWER, &|| false)
            .unwrap(),
        HIGHER,
        &|| false,
    )
    .unwrap();
    assert_eq!(table, expected);
    assert_eq!(&table[8 + 52..8 + 52 + 4], &[20, 21, 22, 23]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn member_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"MemberIndices:\n  - Index: 0\n    Player: 1\n    Friend1: 2\n    Friend2: 3\n    FriendWorld: 4\n";
    let fixture = Kh2Fixture::new();
    let mut wrong_target =
        member_patch_operation_from("test.member-target", "content/member.yml", YAML);
    wrong_target.target = AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap());
    let mut wrong_selector =
        member_patch_operation_from("test.member-selector", "content/member.yml", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_selector.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"xxxx",
    };
    let inner = member_patch_operation_from("test.member-nested", "content/member.yml", YAML);
    let PatchAction::Transform(inner_recipe) = inner.action else {
        unreachable!();
    };
    let nested = PatchOperation {
        source_mod: inner.source_mod,
        target: inner.target,
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 1,
                    name: *b"nest",
                },
                action: ArchiveEntryAction::Transform(Box::new(inner_recipe)),
            }],
        }),
    };
    for operation in [wrong_target, wrong_selector, nested] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("03system.bin", &member_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![member_patch_operation_from(
            "test.member-cancel",
            "content/member.yml",
            YAML,
        )],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_area_info_patches_compose_install_and_roll_back_exactly() {
    const LOWER: &[u8] = b"End of Sea:\n  0:\n    Voice: 30\n    SoundEffectBank1: 300\n";
    const HIGHER: &[u8] = b"EndOfSea:\n  0:\n    Voice: 40\n";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/arif-lower.yml", LOWER),
        ("content/arif-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &area_info_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            area_info_patch_operation_from("test.arif-lower", "content/arif-lower.yml", LOWER),
            area_info_patch_operation_from("test.arif-higher", "content/arif-higher.yml", HIGHER),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"arif",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let expected = moogle_formats_kh2_list::patch_area_info_table(
        &moogle_formats_kh2_list::patch_area_info_table(&area_info_table_fixture(), LOWER, &|| {
            false
        })
        .unwrap(),
        HIGHER,
        &|| false,
    )
    .unwrap();
    assert_eq!(table, expected);
    let end_of_sea = u16::from_le_bytes(table[14..16].try_into().unwrap()) as usize;
    assert_eq!(
        u16::from_le_bytes(table[end_of_sea + 48..end_of_sea + 50].try_into().unwrap()),
        40
    );
    assert_eq!(
        u32::from_le_bytes(table[end_of_sea + 8..end_of_sea + 12].try_into().unwrap()),
        300
    );
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn area_info_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"End of Sea:\n  0:\n    Voice: 1\n";
    let fixture = Kh2Fixture::new();
    let mut wrong_target =
        area_info_patch_operation_from("test.arif-target", "content/arif.yml", YAML);
    wrong_target.target = AssetTarget::Path(VirtualPath::new("00battle.bin").unwrap());
    let mut wrong_selector =
        area_info_patch_operation_from("test.arif-selector", "content/arif.yml", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_selector.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"xxxx",
    };
    let inner = area_info_patch_operation_from("test.arif-nested", "content/arif.yml", YAML);
    let PatchAction::Transform(inner_recipe) = inner.action else {
        unreachable!();
    };
    let nested = PatchOperation {
        source_mod: inner.source_mod,
        target: inner.target,
        action: PatchAction::Transform(ArchiveRecipe {
            format: ArchiveFormat::BarV1,
            entries: vec![ArchiveEntryRecipe {
                selector: ArchiveEntrySelector::Named {
                    kind: 1,
                    name: *b"nest",
                },
                action: ArchiveEntryAction::Transform(Box::new(inner_recipe)),
            }],
        }),
    };
    for operation in [wrong_target, wrong_selector, nested] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("03system.bin", &area_info_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![area_info_patch_operation_from(
            "test.arif-cancel",
            "content/arif.yml",
            YAML,
        )],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_synthesis_recipe_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- Id: 7\n  Unlock: FreeDevelopment3\n  Rank: 9\n  Item: 321\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("mixdata.bar", &synthesis_recipe_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(fixture.id, vec![synthesis_recipe_patch_operation(YAML)]).unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 45,
            name: *b"reci",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u16::from_le_bytes(table[16..18].try_into().unwrap()), 7);
    assert_eq!(table[18], 3);
    assert_eq!(table[19], 9);
    assert_eq!(u16::from_le_bytes(table[20..22].try_into().unwrap()), 321);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_root_synthesis_recipe_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- Id: 7\n  Unlock: FreeDevelopment3\n  Rank: 9\n  Item: 321\n";
    let fixture = Kh2Fixture::new();
    let original_table = synthesis_recipe_table_fixture();
    let original = plaintext_pair_with_bar("synthesis.bin", &original_table);
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![root_synthesis_recipe_patch_operation(YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut table = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut table, &mut |_, _| true)
        .unwrap();
    assert_eq!(u16::from_le_bytes(table[16..18].try_into().unwrap()), 7);
    assert_eq!(table[18], 3);
    assert_eq!(table[19], 9);
    assert_eq!(u16::from_le_bytes(table[20..22].try_into().unwrap()), 321);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn synthesis_patch_rejects_wrong_target_and_selector() {
    const YAML: &[u8] = b"- { Id: 7, Item: 321 }";
    let fixture = Kh2Fixture::new();
    let mut wrong_target = synthesis_recipe_patch_operation(YAML);
    wrong_target.target = AssetTarget::Path(VirtualPath::new("03system.bin").unwrap());
    let mut wrong_selector = synthesis_recipe_patch_operation(YAML);
    let PatchAction::Transform(recipe) = &mut wrong_selector.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 45,
        name: *b"cond",
    };
    for operation in [wrong_target, wrong_selector] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_place_patches_compose_install_and_roll_back_exactly() {
    const LOWER: &[u8] = b"- MessageId: 200\n  Padding: 2\n";
    const HIGHER: &[u8] = b"- Index: 1\n  MessageId: 300\n  Padding: 3\n";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/place-lower.yml", LOWER),
        ("content/place-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("msg/us/place.bin", &place_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            place_patch_operation_from(
                "msg/us/place.bin",
                "test.place-lower",
                "content/place-lower.yml",
                LOWER,
            ),
            place_patch_operation_from(
                "msg/us/place.bin",
                "test.place-higher",
                "content/place-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"al\0\0",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(table, [200_u16, 2, 300, 3].map(u16::to_le_bytes).concat());
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn place_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"- MessageId: 200\n";
    let fixture = Kh2Fixture::new();
    let wrong_language = place_patch_operation_from(
        "msg/de/place.bin",
        "test.place-language",
        "content/place.yml",
        YAML,
    );
    let mut wrong_name = place_patch_operation_from(
        "msg/us/place.bin",
        "test.place-selector",
        "content/place.yml",
        YAML,
    );
    let PatchAction::Transform(recipe) = &mut wrong_name.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"bad!",
    };
    let wrong_root = PatchOperation {
        source_mod: wrong_language.source_mod.clone(),
        target: AssetTarget::Path(VirtualPath::new("msg/us/place.bin").unwrap()),
        action: PatchAction::ListPatch {
            kind: ListPatchKind::Kh2Place,
            patches: match &wrong_language.action {
                PatchAction::Transform(recipe) => match &recipe.entries[0].action {
                    ArchiveEntryAction::ListPatch { patches, .. } => patches.clone(),
                    _ => unreachable!(),
                },
                _ => unreachable!(),
            },
        },
    };
    for operation in [wrong_language, wrong_name, wrong_root] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("msg/us/place.bin", &place_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![place_patch_operation_from(
            "msg/us/place.bin",
            "test.place-cancel",
            "content/place.yml",
            YAML,
        )],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_system_params_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"CeilingStop: 9.5\nAntiFormDriveCount: -4\nDefenseMasterRatio: 17\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &system_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![system_params_patch_operation("03system.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let preferences = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 1,
            name: *b"pref",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let preferences_len = preferences.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(preferences),
        preferences_len,
        BarSelector::Named {
            kind: 2,
            name: *b"sstm",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(f32::from_le_bytes(table[8..12].try_into().unwrap()), 9.5);
    assert_eq!(i32::from_le_bytes(table[148..152].try_into().unwrap()), -4);
    assert_eq!(i32::from_le_bytes(table[384..388].try_into().unwrap()), 17);
    assert_eq!(&table[12..148], &system_params_table_fixture()[12..148]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_system_params_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"CeilingStop: 40\nDefenseMasterRatio: 41\n";
    const HIGHER: &[u8] = b"CeilingStop: 50\n";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/sstm-lower.yml", LOWER),
        ("content/sstm-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &system_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            system_params_patch_operation_from(
                "03system.bin",
                "test.system-lower",
                "content/sstm-lower.yml",
                LOWER,
            ),
            system_params_patch_operation_from(
                "03system.bin",
                "test.system-higher",
                "content/sstm-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let preferences = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 1,
            name: *b"pref",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let preferences_len = preferences.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(preferences),
        preferences_len,
        BarSelector::Named {
            kind: 2,
            name: *b"sstm",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(f32::from_le_bytes(table[8..12].try_into().unwrap()), 50.0);
    assert_eq!(i32::from_le_bytes(table[384..388].try_into().unwrap()), 41);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn system_params_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"CeilingStop: 2";
    let fixture = Kh2Fixture::new();
    let mut wrong_outer_kind = system_params_patch_operation("03system.bin", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_outer_kind.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"pref",
    };
    let mut wrong_inner_name = system_params_patch_operation("03system.bin", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_inner_name.action else {
        unreachable!();
    };
    let ArchiveEntryAction::Transform(nested) = &mut recipe.entries[0].action else {
        unreachable!();
    };
    nested.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"sklt",
    };
    for operation in [
        system_params_patch_operation("00battle.bin", YAML),
        wrong_outer_kind,
        wrong_inner_name,
    ] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("03system.bin", &system_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![system_params_patch_operation("03system.bin", YAML)],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_fmab_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- HighJumpHeight: 178\n  AirDodgeHeight: 86\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &fmab_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan =
        PatchPlan::new(fixture.id, vec![fmab_patch_operation("03system.bin", YAML)]).unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let preferences = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 1,
            name: *b"pref",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let preferences_len = preferences.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(preferences),
        preferences_len,
        BarSelector::Named {
            kind: 2,
            name: *b"fmab",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(f32::from_le_bytes(table[12..16].try_into().unwrap()), 178.0);
    assert_eq!(f32::from_le_bytes(table[16..20].try_into().unwrap()), 86.0);
    assert!(table[20..80].iter().all(|byte| *byte == 0));
    assert_eq!(&table[80..], &fmab_table_fixture()[80..]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_fmab_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"Entries:\n  0:\n    HighJumpHeight: 40\n    AirDodgeHeight: 41\n";
    const HIGHER: &[u8] = b"Entries:\n  0:\n    HighJumpHeight: 50\n";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/fmab-lower.yml", LOWER),
        ("content/fmab-higher.yml", HIGHER),
    ];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &fmab_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            fmab_patch_operation_from(
                "03system.bin",
                "test.fmab-lower",
                "content/fmab-lower.yml",
                LOWER,
            ),
            fmab_patch_operation_from(
                "03system.bin",
                "test.fmab-higher",
                "content/fmab-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let preferences = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 1,
            name: *b"pref",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    let preferences_len = preferences.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(preferences),
        preferences_len,
        BarSelector::Named {
            kind: 2,
            name: *b"fmab",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(f32::from_le_bytes(table[12..16].try_into().unwrap()), 50.0);
    assert_eq!(f32::from_le_bytes(table[16..20].try_into().unwrap()), 0.0);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn fmab_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"- HighJumpHeight: 2";
    let fixture = Kh2Fixture::new();
    let mut wrong_outer_kind = fmab_patch_operation("03system.bin", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_outer_kind.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"pref",
    };
    let mut wrong_inner_name = fmab_patch_operation("03system.bin", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_inner_name.action else {
        unreachable!();
    };
    let ArchiveEntryAction::Transform(nested) = &mut recipe.entries[0].action else {
        unreachable!();
    };
    nested.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"sstm",
    };
    for operation in [
        fmab_patch_operation("00battle.bin", YAML),
        wrong_outer_kind,
        wrong_inner_name,
    ] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("03system.bin", &fmab_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan =
        PatchPlan::new(fixture.id, vec![fmab_patch_operation("03system.bin", YAML)]).unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_party_params_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"Sora:\n  WalkSpeed: 5.5\nValorForm:\n  RunSpeed: 6.5\n";
    const HEADER_BYTES: usize = 4 + 70 * 4;
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &party_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![party_params_patch_operation("03system.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let table = read_nested_system_table(&fixture, *b"prty");
    assert_eq!(
        &table[..HEADER_BYTES],
        &party_params_table_fixture()[..HEADER_BYTES]
    );
    assert_eq!(
        f32::from_le_bytes(table[HEADER_BYTES..HEADER_BYTES + 4].try_into().unwrap()),
        5.5
    );
    assert_eq!(
        f32::from_le_bytes(
            table[HEADER_BYTES + 4..HEADER_BYTES + 8]
                .try_into()
                .unwrap()
        ),
        6.5
    );
    assert_eq!(
        &table[HEADER_BYTES + 8..],
        &party_params_table_fixture()[HEADER_BYTES + 8..]
    );
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_party_params_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"Sora:\n  WalkSpeed: 40\n  RunSpeed: 41\n";
    const HIGHER: &[u8] = b"ValorForm:\n  WalkSpeed: 50\n";
    const CONTENT: &[(&str, &[u8])] = &[
        ("content/prty-lower.yml", LOWER),
        ("content/prty-higher.yml", HIGHER),
    ];
    const HEADER_BYTES: usize = 4 + 70 * 4;
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &party_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            party_params_patch_operation_from(
                "03system.bin",
                "test.party-lower",
                "content/prty-lower.yml",
                LOWER,
            ),
            party_params_patch_operation_from(
                "03system.bin",
                "test.party-higher",
                "content/prty-higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let table = read_nested_system_table(&fixture, *b"prty");
    assert_eq!(
        f32::from_le_bytes(table[HEADER_BYTES..HEADER_BYTES + 4].try_into().unwrap()),
        50.0
    );
    assert_eq!(
        f32::from_le_bytes(
            table[HEADER_BYTES + 4..HEADER_BYTES + 8]
                .try_into()
                .unwrap()
        ),
        41.0
    );
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn party_params_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"Sora: { WalkSpeed: 2 }";
    let fixture = Kh2Fixture::new();
    let mut wrong_outer_kind = party_params_patch_operation("03system.bin", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_outer_kind.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"pref",
    };
    let mut wrong_inner_name = party_params_patch_operation("03system.bin", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_inner_name.action else {
        unreachable!();
    };
    let ArchiveEntryAction::Transform(nested) = &mut recipe.entries[0].action else {
        unreachable!();
    };
    nested.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"fmab",
    };
    for operation in [
        party_params_patch_operation("00battle.bin", YAML),
        wrong_outer_kind,
        wrong_inner_name,
    ] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("03system.bin", &party_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![party_params_patch_operation("03system.bin", YAML)],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn kh2_player_params_patch_installs_and_rolls_back_exactly() {
    const YAML: &[u8] = b"- { Id: 7, Character: 1, Ap: 200 }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("00battle.bin", &player_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![player_params_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let table = read_root_table(&fixture, *b"plrp");
    assert_eq!(table[8 + 5], 200);
    assert_eq!(&table[..8 + 5], &player_params_table_fixture()[..8 + 5]);
    assert_eq!(&table[8 + 6..], &player_params_table_fixture()[8 + 6..]);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn player_params_patch_rejects_wrong_routes_and_cancellation_before_staging() {
    const YAML: &[u8] = b"- { Id: 7, Character: 1, Ap: 2 }";
    let fixture = Kh2Fixture::new();
    let mut wrong_selector = player_params_patch_operation("00battle.bin", YAML);
    let PatchAction::Transform(recipe) = &mut wrong_selector.action else {
        unreachable!();
    };
    recipe.entries[0].selector = ArchiveEntrySelector::Named {
        kind: 2,
        name: *b"prty",
    };
    for operation in [
        player_params_patch_operation("03system.bin", YAML),
        wrong_selector,
    ] {
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }

    let original = plaintext_pair_with_bar("00battle.bin", &player_params_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![player_params_patch_operation("00battle.bin", YAML)],
    )
    .unwrap();
    assert!(matches!(
        fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| false),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn treasure_list_patches_compose_low_to_high_precedence() {
    const LOWER: &[u8] = b"2:\n  ItemId: 100\n  EventId: 4660\n";
    const HIGHER: &[u8] = b"2:\n  ItemId: 200\n";
    const CONTENT: &[(&str, &[u8])] =
        &[("content/lower.yml", LOWER), ("content/higher.yml", HIGHER)];
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &treasure_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![
            treasure_patch_operation_from(
                "kh2_room0.ard",
                "test.treasure-lower",
                "content/lower.yml",
                LOWER,
            ),
            treasure_patch_operation_from(
                "kh2_room0.ard",
                "test.treasure-higher",
                "content/higher.yml",
                HIGHER,
            ),
        ],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &PathProvider(CONTENT), &fixture.stage, &mut |_| true)
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"trsr",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(&table[6..8], &200_u16.to_le_bytes());
    assert_eq!(&table[12..14], &4660_u16.to_le_bytes());
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn treasure_list_patch_is_game_gated_and_cancellable_without_partial_stage() {
    const YAML: &[u8] = b"2: { ItemId: 347 }";
    let kh1 = Fixture::new();
    let kh1_plan =
        PatchPlan::new(kh1.id, vec![treasure_patch_operation("room0.ard", YAML)]).unwrap();
    assert!(matches!(
        kh1.adapter().validate_plan(&kh1_plan, &mut |_| true),
        Err(Error::Unsupported(_))
    ));
    kh1.assert_original();

    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("kh2_room0.ard", &treasure_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![treasure_patch_operation("kh2_room0.ard", YAML)],
    )
    .unwrap();
    let calls = std::cell::Cell::new(0);
    fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| {
            calls.set(calls.get() + 1);
            true
        })
        .unwrap();
    for stop in 1..=calls.get() {
        let current = std::cell::Cell::new(0);
        let result = fixture
            .adapter()
            .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| {
                current.set(current.get() + 1);
                current.get() != stop
            });
        assert!(result.is_err(), "cancel boundary {stop}");
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
        assert_eq!(
            fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
            original.1
        );
    }
}

#[test]
fn kh2_local_set_patch_is_installed_and_rolled_back_exactly() {
    const YAML: &[u8] =
        b"- { ProgramId: 0x40, MapNumber: 7 }\n- { ProgramId: 0x1301, MapNumber: 1 }\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("07localset.bin", &local_set_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![local_set_patch_operation("07localset.bin", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Position(4),
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(table[4..8].try_into().unwrap()), 3);
    assert_eq!(&table[12..16], &[0x40, 0, 7, 0]);
    assert_eq!(&table[16..20], &[0x01, 0x13, 1, 0]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn local_set_list_patch_rejects_the_wrong_container_or_selector_before_staging() {
    const YAML: &[u8] = b"- { ProgramId: 0x1301, MapNumber: 1 }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        local_set_patch_operation("kh2_room0.ard", YAML),
        local_set_patch_operation("07localset.bin", YAML),
    ] {
        if let PatchAction::Transform(recipe) = &mut operation.action
            && operation.target == AssetTarget::Path(VirtualPath::new("07localset.bin").unwrap())
        {
            recipe.entries[0].selector = ArchiveEntrySelector::Position(3);
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_item_patch_is_installed_and_rolled_back_exactly() {
    const YAML: &[u8] = b"Items:\n- { Id: 1, Name: 100 }\n- { Id: 2, Type: Keyblade, InsertAfter: 1 }\nStats:\n- { Id: 7, Attack: 9 }\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &item_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan =
        PatchPlan::new(fixture.id, vec![item_patch_operation("03system.bin", YAML)]).unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"item",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(table[4..8].try_into().unwrap()), 2);
    assert_eq!(u16::from_le_bytes(table[16..18].try_into().unwrap()), 100);
    assert_eq!(u16::from_le_bytes(table[32..34].try_into().unwrap()), 2);
    assert_eq!(table[34], 2);
    let stats = 8 + 2 * 24;
    assert_eq!(table[stats + 8 + 4], 9);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn item_list_patch_rejects_the_wrong_container_or_selector_before_staging() {
    const YAML: &[u8] = b"Items: [{ Id: 1, Name: 2 }]";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        item_patch_operation("system.bin", YAML),
        item_patch_operation("03system.bin", YAML),
    ] {
        if let PatchAction::Transform(recipe) = &mut operation.action
            && operation.target == AssetTarget::Path(VirtualPath::new("03system.bin").unwrap())
        {
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"trsr",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_shop_patch_is_installed_and_rolled_back_exactly() {
    const YAML: &[u8] = b"ProductEntryHelpers:\n- { ProductIndex: 0, ItemID: 67 }\nValidProductEntryHelpers:\n- { ProductIndex: 0, ItemID: 67 }\n";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("03system.bin", &shop_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan =
        PatchPlan::new(fixture.id, vec![shop_patch_operation("03system.bin", YAML)]).unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: *b"shop",
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u16::from_le_bytes(table[48..50].try_into().unwrap()), 67);
    assert_eq!(u16::from_le_bytes(table[52..54].try_into().unwrap()), 67);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn shop_list_patch_rejects_the_wrong_container_or_selector_before_staging() {
    const YAML: &[u8] = b"ProductEntryHelpers: [{ ProductIndex: 0, ItemID: 67 }]";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        shop_patch_operation("system.bin", YAML),
        shop_patch_operation("03system.bin", YAML),
    ] {
        if let PatchAction::Transform(recipe) = &mut operation.action
            && operation.target == AssetTarget::Path(VirtualPath::new("03system.bin").unwrap())
        {
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: *b"item",
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_libretto_patch_is_installed_and_rolled_back_exactly() {
    const YAML: &[u8] = b"- { TalkMessageId: 0x1301, Type: 2, Contents: [{ CodeType: 1, Unknown: 1, TextId: 0x5501 }] }";
    let fixture = Kh2Fixture::new();
    let original = plaintext_pair_with_bar("libretto-hb.bar", &libretto_bar_fixture());
    fs::write(fixture.game.join("Image/dt/kh2_first.hed"), &original.0).unwrap();
    fs::write(fixture.game.join("Image/dt/kh2_first.pkg"), &original.1).unwrap();
    let plan = PatchPlan::new(
        fixture.id,
        vec![libretto_patch_operation("libretto-hb.bar", YAML)],
    )
    .unwrap();
    let prepared = fixture
        .adapter()
        .prepare(&plan, &Provider(YAML), &fixture.stage, &mut |_| true)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();

    let hed = fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap();
    let mut pkg = File::open(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap();
    let index = Index::read(&mut Cursor::new(hed), pkg.metadata().unwrap().len()).unwrap();
    let bundle = Bundle::read(&mut pkg, &index.entries()[0]).unwrap();
    let mut rebuilt = Vec::new();
    bundle
        .copy_plaintext_base(&mut pkg, &mut rebuilt, &mut |_, _| true)
        .unwrap();
    let rebuilt_len = rebuilt.len() as u64;
    let table = read_entry_bounded(
        &mut Cursor::new(rebuilt),
        rebuilt_len,
        BarSelector::Named {
            kind: 2,
            name: [b'h', b'b', 0, 0],
        },
        moogle_formats_kh2_list::MAX_TABLE_BYTES,
        &|| false,
    )
    .unwrap();
    assert_eq!(u32::from_le_bytes(table[4..8].try_into().unwrap()), 2);
    assert_eq!(&table[16..20], &[0x01, 0x13, 2, 0]);
    assert_eq!(u32::from_le_bytes(table[20..24].try_into().unwrap()), 28);
    assert_eq!(&table[28..36], &[1, 0, 1, 0, 0x01, 0x55, 0, 0]);
    assert_eq!(&table[36..40], &[0; 4]);
    drop(pkg);
    drop(prepared);

    FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap()
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.hed")).unwrap(),
        original.0
    );
    assert_eq!(
        fs::read(fixture.game.join("Image/dt/kh2_first.pkg")).unwrap(),
        original.1
    );
}

#[test]
fn libretto_patch_rejects_a_mismatched_world_or_selector_before_staging() {
    const YAML: &[u8] = b"- { TalkMessageId: 0x1301, Type: 2, Contents: [] }";
    let fixture = Kh2Fixture::new();
    for mut operation in [
        libretto_patch_operation("libretto-tt.bar", YAML),
        libretto_patch_operation("libretto-hb.bin", YAML),
        libretto_patch_operation("libretto-hb.bar", YAML),
    ] {
        if let PatchAction::Transform(recipe) = &mut operation.action
            && operation.target == AssetTarget::Path(VirtualPath::new("libretto-hb.bar").unwrap())
        {
            recipe.entries[0].selector = ArchiveEntrySelector::Named {
                kind: 2,
                name: [b't', b't', 0, 0],
            };
        }
        let plan = PatchPlan::new(fixture.id, vec![operation]).unwrap();
        assert!(matches!(
            fixture.adapter().validate_plan(&plan, &mut |_| true),
            Err(Error::Unsupported(_))
        ));
        assert_eq!(fs::read_dir(&fixture.stage).unwrap().count(), 0);
    }
}

#[test]
fn kh2_lua_and_assets_share_a_recoverable_snapshot_and_cancellation_restores_originals() {
    let fixture = Kh2Fixture::new();
    let prepared = fixture
        .adapter()
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement voice"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    let prepared = prepared
        .with_lua_backend(
            lua_backend::BackendFiles::synthetic_for(&fixture.game, KH2_GAME),
            &lua_backend::inspect_installation(
                &fixture.game,
                &[],
                KH2_GAME,
                true,
                &[],
                &mut |_| true,
            )
            .unwrap(),
            &mut |_| true,
        )
        .unwrap();
    let transaction = prepared
        .install(&mut |_| true, &mut |_| InstallControl::Continue)
        .unwrap();
    let config: toml::Table =
        toml::from_str(&fs::read_to_string(fixture.game.join("LuaBackend.toml")).unwrap()).unwrap();
    assert!(!config["kh2"]["scripts"].as_array().unwrap().is_empty());
    assert!(config["kh1"]["scripts"].as_array().unwrap().is_empty());
    let mut installer = FileInstaller::open_existing(&fixture.game)
        .unwrap()
        .unwrap();
    installer
        .rollback(transaction, &mut |_| InstallControl::Continue)
        .unwrap();
    for name in lua_backend::OWNED_FILES {
        assert!(!fixture.game.join(name).exists());
    }
    assert!(!fixture.game.join(lua_backend::SCRIPT_DIR).exists());
    fixture.assert_original();

    let prepared = fixture
        .adapter()
        .prepare(
            &fixture.plan(),
            &Provider(b"replacement voice"),
            &fixture.stage,
            &mut |_| true,
        )
        .unwrap();
    assert!(
        prepared
            .install(&mut |_| true, &mut |event| {
                if event == InstallEvent::AfterReplace(0) {
                    InstallControl::Cancel
                } else {
                    InstallControl::Continue
                }
            })
            .is_err()
    );
    fixture.assert_original();
}
