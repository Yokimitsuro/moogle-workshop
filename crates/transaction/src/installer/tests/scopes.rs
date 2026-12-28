//! Moving what was installed to another scope.

use super::*;

#[test]
fn committed_transaction_can_move_between_scopes_and_roll_back_there() {
    let f = Fixture::new();
    let (plan, build) = f.build();
    let mut profiles = f.open();
    let transaction = profiles
        .install(&plan, &build, valid, &mut keep_going)
        .unwrap();
    f.installed();

    let mut tools = FileInstaller::open_scoped(
        &f.game(),
        profiles.installation_id(),
        InstallerScope::ExternalTools,
    )
    .unwrap();
    profiles
        .transfer_transaction_to(transaction, &mut tools)
        .unwrap();
    assert!(profiles.transactions().unwrap().is_empty());
    assert_eq!(tools.transactions().unwrap().len(), 1);

    tools.rollback(transaction, &mut keep_going).unwrap();
    f.original();
}
