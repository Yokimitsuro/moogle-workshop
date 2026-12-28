use super::*;
#[test]
fn transfers_must_fit_one_explicit_range() {
    let p = MemoryPolicy::new(
        1024,
        vec![
            MemoryRange {
                rva: 16..32,
                writable: false,
            },
            MemoryRange {
                rva: 32..64,
                writable: true,
            },
        ],
    )
    .unwrap();
    assert!(p.check(16, 8, false).is_ok());
    assert!(p.check(16, 1, true).is_err());
    assert!(p.check(28, 8, false).is_err());
    assert!(p.check(32, 4, true).is_ok());
    assert!(p.check(63, 2, true).is_err());
    assert!(p.check(u64::MAX, 8, false).is_err());
    assert!(p.check(32, 0, false).is_err());
    assert!(p.check(32, MAX_TRANSFER + 1, false).is_err());
}

#[test]
fn refuses_overlaps_and_ranges_outside_image() {
    for ranges in [
        vec![],
        vec![MemoryRange {
            rva: 10..10,
            writable: true,
        }],
        vec![MemoryRange {
            rva: 10..65,
            writable: false,
        }],
        vec![
            MemoryRange {
                rva: 10..20,
                writable: false,
            },
            MemoryRange {
                rva: 19..30,
                writable: true,
            },
        ],
    ] {
        assert!(MemoryPolicy::new(64, ranges).is_err());
    }
}
