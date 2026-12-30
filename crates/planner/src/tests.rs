use crate::{MAX_PLAN_OPERATIONS, ModIntent, ModOperationIntent, PatchPlanner, PlannerError};
use moogle_domain::{
    AssetTarget, ContentRef, Digest, InstallationId, ModId, PatchAction, VirtualPath,
};

fn replacement(mod_id: &ModId, target: &str, size: u64) -> ModOperationIntent {
    ModOperationIntent {
        target: AssetTarget::Path(VirtualPath::new(target).expect("valid target")),
        action: PatchAction::Replace(ContentRef {
            package: mod_id.clone(),
            path: VirtualPath::new("files/replacement.bin").expect("valid content path"),
            size,
            digest: Digest::new([0; 32]),
        }),
        target_is_optional: false,
    }
}

#[test]
fn orders_by_priority_then_mod_id() {
    let high = ModId::new("z.high").expect("valid ID");
    let low = ModId::new("a.low").expect("valid ID");
    let outcome = PatchPlanner::plan(
        InstallationId::new(),
        vec![
            ModIntent {
                mod_id: high.clone(),
                priority: 10,
                operations: vec![replacement(&high, "asset.bin", 2)],
            },
            ModIntent {
                mod_id: low.clone(),
                priority: 0,
                operations: vec![replacement(&low, "other.bin", 3)],
            },
        ],
    )
    .expect("planning should succeed");

    assert_eq!(outcome.plan.operations()[0].source_mod, low);
    assert_eq!(outcome.plan.operations()[1].source_mod, high);
    assert_eq!(outcome.plan.required_staging_bytes(), 5);
}

#[test]
fn preserves_optional_target_markers_in_plan_order() {
    let mod_id = ModId::new("test.optional").unwrap();
    let mut operation = replacement(&mod_id, "optional.bin", 1);
    operation.target_is_optional = true;
    let outcome = PatchPlanner::plan(
        InstallationId::new(),
        vec![ModIntent {
            mod_id,
            priority: 0,
            operations: vec![operation],
        }],
    )
    .unwrap();
    assert!(outcome.plan.target_is_optional(0));
}

#[test]
fn reports_cross_mod_target_conflicts() {
    let first = ModId::new("z.first").expect("valid ID");
    let second = ModId::new("a.second").expect("valid ID");
    let outcome = PatchPlanner::plan(
        InstallationId::new(),
        vec![
            ModIntent {
                mod_id: second.clone(),
                priority: 1,
                operations: vec![replacement(&second, "same.bin", 1)],
            },
            ModIntent {
                mod_id: first.clone(),
                priority: 0,
                operations: vec![replacement(&first, "same.bin", 1)],
            },
        ],
    )
    .expect("planning should succeed");

    assert_eq!(outcome.conflicts.len(), 1);
    assert_eq!(outcome.conflicts[0].mods, vec![first, second]);
}

#[test]
fn rejects_unbounded_operation_counts_before_flattening() {
    let mod_id = ModId::new("large.mod").expect("valid ID");
    let operation = replacement(&mod_id, "asset.bin", 1);
    let result = PatchPlanner::plan(
        InstallationId::new(),
        vec![ModIntent {
            mod_id,
            priority: 0,
            operations: vec![operation; MAX_PLAN_OPERATIONS + 1],
        }],
    );

    assert!(matches!(
        result,
        Err(PlannerError::TooManyOperations { .. })
    ));
}

#[test]
fn rejects_content_owned_by_another_package() {
    let owner = ModId::new("a.owner").expect("valid ID");
    let intruder = ModId::new("b.intruder").expect("valid ID");
    let result = PatchPlanner::plan(
        InstallationId::new(),
        vec![ModIntent {
            mod_id: intruder,
            priority: 0,
            operations: vec![replacement(&owner, "asset.bin", 1)],
        }],
    );

    assert!(matches!(
        result,
        Err(PlannerError::ContentOwnerMismatch { .. })
    ));
}
