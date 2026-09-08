use super::*;
use std::cell::Cell;

const FULL: &[u8] = br#"
- Type: 6
  Flag: 1
  Id: 231
  Teleport: { Place: 1, Door: 2, World: 3, Unknown: 4 }
  Unk20: 287454020
  Unk24: 1432778632
  Entities:
  - ObjectId: 570
    PositionX: -370
    PositionY: -410
    PositionZ: 870
    RotationX: 1
    RotationY: 2
    RotationZ: 3
    SpawnType: 4
    SpawnArgument: 5
    Serial: 8
    Argument1: 99
    Argument2: 10
    ReactionCommand: 11
    SpawnDelay: 12
    Command: 13
    SpawnRange: 14
    Level: 15
    Medal: 16
  EventActivators:
  - Shape: 1
    Option: 2
    PositionX: 3
    PositionY: 4
    PositionZ: 5
    ScaleX: 6
    ScaleY: 7
    ScaleZ: 8
    RotationX: 9
    RotationY: 10
    RotationZ: 11
    Flags: 305419896
    Type: 12
    OnBgGroup: 13
    OffBgGroup: 14
  WalkPath:
  - Serial: 156
    Flag: 1
    Id: 2
    Positions:
    - { X: 10, Y: 20, Z: 30 }
    - { X: 40, Y: 50, Z: 60 }
  ReturnParameters:
  - Id: 1
    Type: 2
    Rate: 3
    EntryType: 4
    Argument04: -5
    Argument08: 6
    Argument0c: -7
  Signals: []
"#;

#[test]
fn compiles_every_verified_record_layout() {
    let output = compile_spawnpoint(FULL, &|| false).unwrap();
    assert_eq!(output.len(), 8 + 44 + 64 + 64 + 8 + 24 + 16);
    assert_eq!(&output[0..8], &[2, 0, 0, 0, 1, 0, 0, 0]);
    assert_eq!(
        &output[8..24],
        &[6, 1, 231, 0, 1, 0, 1, 0, 1, 0, 1, 0, 0, 0, 0, 0]
    );
    assert_eq!(&output[24..28], &[1, 2, 3, 4]);
    assert_eq!(&output[28..32], &287454020_u32.to_le_bytes());
    assert_eq!(&output[32..36], &1432778632_u32.to_le_bytes());

    let entity = 52;
    assert_eq!(&output[entity..entity + 4], &570_u32.to_le_bytes());
    assert_eq!(&output[entity + 28..entity + 32], &[4, 5, 8, 0]);
    assert_eq!(&output[entity + 44..entity + 46], &[15, 16]);
    assert!(
        output[entity + 46..entity + 64]
            .iter()
            .all(|byte| *byte == 0)
    );

    let event = entity + 64;
    assert_eq!(&output[event..event + 4], &[1, 2, 0, 0]);
    assert_eq!(
        &output[event + 40..event + 44],
        &305419896_u32.to_le_bytes()
    );
    assert_eq!(&output[event + 44..event + 50], &[12, 0, 13, 0, 14, 0]);

    let walk = event + 64;
    assert_eq!(&output[walk..walk + 8], &[156, 0, 2, 0, 1, 0, 2, 0]);
    let returns = walk + 8 + 24;
    assert_eq!(&output[returns..returns + 4], &[1, 2, 3, 4]);
    assert_eq!(&output[returns + 4..returns + 8], &(-5_i32).to_le_bytes());
    assert_eq!(&output[returns + 8..returns + 12], &6_i32.to_le_bytes());
    assert_eq!(&output[returns + 12..returns + 16], &(-7_i32).to_le_bytes());
}

#[test]
fn permits_empty_files_and_defaults_omitted_fields_to_zero() {
    assert_eq!(
        compile_spawnpoint(b"[]", &|| false).unwrap(),
        vec![2, 0, 0, 0, 0, 0, 0, 0]
    );
    let output = compile_spawnpoint(b"- Entities:\n  - ObjectId: 1\n", &|| false).unwrap();
    assert_eq!(output.len(), 116);
    assert_eq!(output[12], 1);
    assert_eq!(&output[52..56], &1_u32.to_le_bytes());
    assert!(output[56..].iter().all(|byte| *byte == 0));
}

#[test]
fn rejects_unknown_fields_signals_non_finite_and_invalid_ranges() {
    for yaml in [
        "- Unknown: 1\n",
        "- Signals: [{ Id: 1 }]\n",
        "- Entities: [{ PositionX: .nan }]\n",
        "- Type: 256\n",
    ] {
        assert!(
            compile_spawnpoint(yaml.as_bytes(), &|| false).is_err(),
            "accepted {yaml}"
        );
    }
}

#[test]
fn enforces_source_limit_and_cancellation() {
    assert!(matches!(
        compile_spawnpoint(&vec![b' '; MAX_SPAWNPOINT_YAML_BYTES + 1], &|| false),
        Err(SpawnPointError::SourceTooLarge)
    ));

    let complete_calls = Cell::new(0);
    compile_spawnpoint(FULL, &|| {
        complete_calls.set(complete_calls.get() + 1);
        false
    })
    .unwrap();
    for stop in 1..=complete_calls.get() {
        let calls = Cell::new(0);
        assert!(matches!(
            compile_spawnpoint(FULL, &|| {
                calls.set(calls.get() + 1);
                calls.get() == stop
            }),
            Err(SpawnPointError::Cancelled)
        ));
    }
}
