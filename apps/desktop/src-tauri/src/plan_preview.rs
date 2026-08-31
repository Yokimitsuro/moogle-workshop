//! Session-owned immutable previews. Paging never reopens/hashes mod packages.
use super::PatchPlanPreview;
use std::collections::VecDeque;
use std::ops::Range;
use std::sync::Mutex;

pub(super) const PAGE_SIZE: usize = 100;
const MAX_SNAPSHOTS: usize = 4;
const MAX_BYTES: usize = 64 * 1024 * 1024;

#[derive(Default)]
pub(super) struct PreviewCache(Mutex<VecDeque<(usize, PatchPlanPreview)>>);

fn page_range(total: usize, page: usize) -> Result<Range<usize>, String> {
    let start = page.checked_mul(PAGE_SIZE).ok_or("Página no válida")?;
    if start >= total && (total != 0 || page != 0) {
        return Err("Página no válida".into());
    }
    Ok(start..start.saturating_add(PAGE_SIZE).min(total))
}

fn slice(
    snapshot: &PatchPlanPreview,
    operations: usize,
    conflicts: usize,
) -> Result<PatchPlanPreview, String> {
    let operations = page_range(snapshot.operation_count, operations)?;
    let conflicts = page_range(snapshot.conflict_count, conflicts)?;
    Ok(PatchPlanPreview {
        preview_id: snapshot.preview_id.clone(),
        page_size: PAGE_SIZE,
        operation_offset: operations.start,
        conflict_offset: conflicts.start,
        operation_count: snapshot.operation_count,
        conflict_count: snapshot.conflict_count,
        required_staging_bytes: snapshot.required_staging_bytes,
        verified_packages: snapshot.verified_packages,
        installation_bound: false,
        operations: snapshot.operations[operations].to_vec(),
        conflicts: snapshot.conflicts[conflicts].to_vec(),
    })
}

impl PreviewCache {
    pub fn insert(&self, snapshot: PatchPlanPreview) -> Result<PatchPlanPreview, String> {
        // Account for retained allocations, including strings and vector capacity.
        let mut cost = std::mem::size_of::<PatchPlanPreview>() + snapshot.preview_id.capacity();
        cost = cost.saturating_add(
            snapshot
                .operations
                .capacity()
                .saturating_mul(std::mem::size_of::<super::PatchOperationPreview>()),
        );
        cost = cost.saturating_add(
            snapshot
                .conflicts
                .capacity()
                .saturating_mul(std::mem::size_of::<super::PatchConflictPreview>()),
        );
        for op in &snapshot.operations {
            for capacity in [
                op.source_mod.capacity(),
                op.action.capacity(),
                op.target.kind.capacity(),
                op.target.value.capacity(),
                op.content_path.as_ref().map_or(0, String::capacity),
            ] {
                cost = cost.saturating_add(capacity);
            }
        }
        for conflict in &snapshot.conflicts {
            cost = cost
                .saturating_add(conflict.target.kind.capacity())
                .saturating_add(conflict.target.value.capacity());
            cost = cost.saturating_add(
                conflict
                    .mods
                    .capacity()
                    .saturating_mul(std::mem::size_of::<String>()),
            );
            for name in &conflict.mods {
                cost = cost.saturating_add(name.capacity());
            }
        }
        if cost > MAX_BYTES {
            return Err("La vista previa supera el límite de memoria".into());
        }
        let page = slice(&snapshot, 0, 0)?;
        let mut cache = self.0.lock().map_err(|error| error.to_string())?;
        while cache.len() >= MAX_SNAPSHOTS
            || cache.iter().map(|(size, _)| *size).sum::<usize>() + cost > MAX_BYTES
        {
            cache.pop_front();
        }
        cache.push_back((cost, snapshot));
        Ok(page)
    }

    pub fn page(
        &self,
        id: &str,
        operations: usize,
        conflicts: usize,
    ) -> Result<PatchPlanPreview, String> {
        let cache = self.0.lock().map_err(|error| error.to_string())?;
        let (_, snapshot) = cache
            .iter()
            .find(|(_, snapshot)| snapshot.preview_id == id)
            .ok_or("La vista previa ha caducado. Vuelve a generarla.")?;
        slice(snapshot, operations, conflicts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(id: &str, count: usize) -> PatchPlanPreview {
        PatchPlanPreview {
            preview_id: id.into(),
            page_size: PAGE_SIZE,
            operation_offset: 0,
            conflict_offset: 0,
            operation_count: count,
            conflict_count: count,
            required_staging_bytes: 0,
            verified_packages: 1,
            installation_bound: false,
            operations: (0..count)
                .map(|i| super::super::PatchOperationPreview {
                    order: i + 1,
                    source_mod: "fixture".into(),
                    action: "remove".into(),
                    target: super::super::PlanTargetPreview {
                        kind: "path".into(),
                        value: format!("{i}.bin"),
                    },
                    content_path: None,
                    size: None,
                })
                .collect(),
            conflicts: (0..count)
                .map(|i| super::super::PatchConflictPreview {
                    target: super::super::PlanTargetPreview {
                        kind: "path".into(),
                        value: format!("{i}.bin"),
                    },
                    mods: vec!["fixture".into()],
                })
                .collect(),
        }
    }
    #[test]
    fn all_3095_changes_are_reachable_once_with_independent_conflict_paging() {
        let cache = PreviewCache::default();
        assert_eq!(
            cache.insert(fixture("one", 3095)).unwrap().operations.len(),
            100
        );
        let mut orders = Vec::new();
        for page in 0..31 {
            let result = cache.page("one", page, 30).unwrap();
            orders.extend(result.operations.iter().map(|op| op.order));
            assert_eq!(result.conflicts.len(), 95);
            assert_eq!(result.conflict_offset, 3000);
            assert_eq!(result.operation_count, 3095);
        }
        assert_eq!(orders, (1..=3095).collect::<Vec<_>>());
        assert!(cache.page("one", 31, 0).is_err());
        assert!(cache.page("one", usize::MAX, 0).is_err());
    }
    #[test]
    fn empty_exact_boundaries_and_eviction_are_explicit() {
        assert_eq!(page_range(0, 0).unwrap(), 0..0);
        assert!(page_range(0, 1).is_err());
        assert_eq!(page_range(200, 1).unwrap(), 100..200);
        assert!(page_range(200, 2).is_err());
        let cache = PreviewCache::default();
        for i in 0..5 {
            cache.insert(fixture(&i.to_string(), 0)).unwrap();
        }
        assert!(cache.page("0", 0, 0).is_err());
        assert!(cache.page("4", 0, 0).unwrap().operations.is_empty());
        assert!(cache.page("unknown", 0, 0).is_err());
    }
}
