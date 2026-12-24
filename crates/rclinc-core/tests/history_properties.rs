//! The four properties that make replicas converge on one history.

use proptest::prelude::*;
use rclinc_core::{ClipText, DeviceId, Item, LamportTs, merge_items};

/// Few devices, counters and texts, so that ties and duplicates are common.
fn timestamp() -> impl Strategy<Value = LamportTs> {
    (0u64..40, 0u8..3).prop_map(|(counter, device)| LamportTs {
        counter,
        device: DeviceId::from_bytes([device; 32]),
    })
}

fn items() -> impl Strategy<Value = Vec<Item>> {
    prop::collection::vec(
        (timestamp(), 0u8..25).prop_map(|(ts, n)| Item::new(ts, ClipText::new(format!("t{n}")))),
        0..40,
    )
}

fn union(a: &[Item], b: &[Item]) -> Vec<Item> {
    a.iter().chain(b).cloned().collect()
}

proptest! {
    #[test]
    fn merge_is_commutative(a in items(), b in items(), mark in prop::option::of(timestamp())) {
        prop_assert_eq!(merge_items(union(&a, &b), mark), merge_items(union(&b, &a), mark));
    }

    #[test]
    fn merge_is_associative(
        a in items(), b in items(), c in items(), mark in prop::option::of(timestamp()),
    ) {
        let left = merge_items(union(&merge_items(union(&a, &b), mark), &c), mark);
        let right = merge_items(union(&a, &merge_items(union(&b, &c), mark)), mark);
        prop_assert_eq!(left, right);
    }

    #[test]
    fn merge_is_idempotent(a in items(), mark in prop::option::of(timestamp())) {
        let once = merge_items(a, mark);
        prop_assert_eq!(merge_items(once.clone(), mark), once.clone());
        prop_assert_eq!(merge_items(union(&once, &once), mark), once);
    }

    #[test]
    fn merging_truncated_results_equals_merging_everything(
        parts in prop::collection::vec(items(), 1..5), mark in prop::option::of(timestamp()),
    ) {
        let stepwise = parts.iter().fold(Vec::new(), |history, part| {
            merge_items(union(&history, part), mark)
        });
        prop_assert_eq!(stepwise, merge_items(parts.concat(), mark));
    }

    /// Replicas may learn about a clear before or after the items it covers.
    #[test]
    fn a_late_clear_equals_an_early_clear(a in items(), b in items(), mark in timestamp()) {
        let late = merge_items(union(&merge_items(union(&a, &b), None), &[]), Some(mark));
        let early = merge_items(union(&merge_items(a, Some(mark)), &b), Some(mark));
        prop_assert_eq!(late, early);
    }
}
