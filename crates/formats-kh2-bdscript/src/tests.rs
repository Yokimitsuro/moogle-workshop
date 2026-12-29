use std::collections::BTreeMap;

use super::*;

fn document(header: &str, script: &str) -> Vec<u8> {
    format!("---\n{header}\n---\n{script}\n").into_bytes()
}

fn basic_header(trigger: &str) -> String {
    format!(
        "Name: unit\nWorkSize: 4\nStackSize: 8\nTempSize: 12\nTriggers:\n- Key: 1\n  Addr: {trigger}"
    )
}

#[test]
fn assembles_header_trigger_and_return() {
    let bytes = compile_bdscript(
        "main.bdscript",
        &document(&basic_header("start"), "section .text\nstart:\nret"),
        |_| Err("unexpected include".into()),
        &|| false,
    )
    .unwrap();
    assert_eq!(&bytes[..4], b"unit");
    assert_eq!(i32::from_le_bytes(bytes[16..20].try_into().unwrap()), 4);
    assert_eq!(i32::from_le_bytes(bytes[20..24].try_into().unwrap()), 8);
    assert_eq!(i32::from_le_bytes(bytes[24..28].try_into().unwrap()), 12);
    assert_eq!(i32::from_le_bytes(bytes[28..32].try_into().unwrap()), 1);
    assert_eq!(i32::from_le_bytes(bytes[32..36].try_into().unwrap()), 14);
    assert_eq!(&bytes[36..44], &[0; 8]);
    assert_eq!(&bytes[44..], &0x0089_u16.to_le_bytes());
}

#[test]
fn assembles_data_branches_aliases_and_bss() {
    let source = document(
        &basic_header("start"),
        "count equ 12\nsection .text\nstart:\n\
         db 'AI', 0\n\
         dw 0x1234\n\
         pushImm 0x12345678\n\
         pushImmf 1.5\n\
         pushFromPWp slot\n\
         gosub 2, done\n\
         syscall 3, 4\n\
         gosub32 1, done\n\
         done:\n\
         ret\n\
         section .bss\n\
         slot:\n\
         resb count",
    );
    let bytes = compile_bdscript(
        "main.bdscript",
        &source,
        |_| Err("unexpected include".into()),
        &|| false,
    )
    .unwrap();
    assert_eq!(i32::from_le_bytes(bytes[16..20].try_into().unwrap()), 12);
    assert_eq!(&bytes[44..48], b"AI\0\0");
    assert_eq!(
        u16::from_le_bytes(bytes[48..50].try_into().unwrap()),
        0x1234
    );
    assert_eq!(
        u16::from_le_bytes(bytes[50..52].try_into().unwrap()),
        0x0000
    );
    assert_eq!(
        i32::from_le_bytes(bytes[52..56].try_into().unwrap()),
        0x12345678
    );
    assert_eq!(
        u16::from_le_bytes(bytes[66..68].try_into().unwrap()),
        0x0088
    );
}

#[test]
fn resolves_nested_includes_relative_to_each_file() {
    let mut files = BTreeMap::from([
        (
            "parts/first.inc".to_owned(),
            b"section .text\n%include \"nested/second.inc\"\n".to_vec(),
        ),
        (
            "parts/nested/second.inc".to_owned(),
            b"entry:\nret\n".to_vec(),
        ),
    ]);
    let bytes = compile_bdscript(
        "main.bdscript",
        &document(&basic_header("entry"), "%include \"parts/first.inc\""),
        |path| files.remove(path).ok_or_else(|| "missing".to_owned()),
        &|| false,
    )
    .unwrap();
    assert_eq!(i32::from_le_bytes(bytes[32..36].try_into().unwrap()), 14);
    assert_eq!(&bytes[44..], &0x0089_u16.to_le_bytes());
}

#[test]
fn rejects_include_cycles_and_escape_paths() {
    let cycle = compile_bdscript(
        "scripts/main.bdscript",
        &document(&basic_header("1"), "%include \"part.inc\""),
        |path| match path {
            "scripts/part.inc" => Ok(b"%include \"main.bdscript\"\n".to_vec()),
            "scripts/main.bdscript" => Ok(Vec::new()),
            _ => Err("unexpected include".to_owned()),
        },
        &|| false,
    );
    assert!(
        matches!(cycle, Err(BdScriptError::IncludeCycle(path)) if path == "scripts/main.bdscript")
    );

    let escape = compile_bdscript(
        "main.bdscript",
        &document(&basic_header("1"), "%include \"../outside.inc\""),
        |_| Ok(Vec::new()),
        &|| false,
    );
    assert!(matches!(escape, Err(BdScriptError::UnsafeInclude(_))));
}

#[test]
fn cancellation_and_empty_documents_are_explicit() {
    let cancelled = compile_bdscript(
        "main.bdscript",
        &document(&basic_header("1"), "ret"),
        |_| Ok(Vec::new()),
        &|| true,
    );
    assert_eq!(cancelled, Err(BdScriptError::Cancelled));

    let empty = compile_bdscript(
        "main.bdscript",
        &document("IsEmpty: true", ""),
        |_| Ok(Vec::new()),
        &|| false,
    )
    .unwrap();
    assert!(empty.is_empty());
}

#[test]
fn malformed_or_unbounded_sources_fail_closed() {
    let unknown = compile_bdscript(
        "main.bdscript",
        &document(&basic_header("1"), "section .text\nnot_an_opcode"),
        |_| Ok(Vec::new()),
        &|| false,
    );
    assert!(matches!(unknown, Err(BdScriptError::InvalidSource { .. })));

    let large = vec![b'x'; MAX_SOURCE_BYTES + 1];
    assert_eq!(
        compile_bdscript("main.bdscript", &large, |_| Ok(Vec::new()), &|| false),
        Err(BdScriptError::SourceTooLarge)
    );
}

#[test]
fn a_colon_inside_a_text_is_not_a_label() {
    let bytes = compile_bdscript(
        "main.bdscript",
        &document(
            &basic_header("start"),
            "section .text\nstart:\nret\nname:\ndb 'BOMB::ID',0",
        ),
        |_| Ok(Vec::new()),
        &|| false,
    )
    .unwrap();
    assert!(bytes.ends_with(b"BOMB::ID\0\0") || bytes.ends_with(b"BOMB::ID\0"));

    // The number of the line counts the header too.
    let error = compile_bdscript(
        "main.bdscript",
        &document("IsEmpty: true", "section .text\n???"),
        |_| Ok(Vec::new()),
        &|| false,
    );
    assert!(matches!(
        error,
        Err(BdScriptError::InvalidSource { line: 5, .. })
    ));
}
