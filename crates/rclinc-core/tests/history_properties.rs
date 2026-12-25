//! The four properties that make replicas converge on one history.

use std::collections::BTreeSet;

use proptest::prelude::*;
use rclinc_core::{ClipText, DeviceId, Item, LamportTs, merge_items};

/// Which of the devices are members.
fn members() -> impl Strategy<Value = Members> {
    prop::collection::btree_set(0u8..3, 1..=3)
}

type Members = BTreeSet<u8>;

/// Merges for a fixed set of members and a fixed clear mark.
fn merge(items: Vec<Item>, mark: Option<LamportTs>, members: &Members) -> Vec<Item> {
    merge_items(items, mark, |device| {
        members.contains(&device.as_bytes()[0])
    })
}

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
    fn merge_is_commutative(
        a in items(), b in items(), mark in prop::option::of(timestamp()), members in members(),
    ) {
        prop_assert_eq!(merge(union(&a, &b), mark, &members), merge(union(&b, &a), mark, &members));
    }

    #[test]
    fn merge_is_associative(
        a in items(), b in items(), c in items(), mark in prop::option::of(timestamp()),
        members in members(),
    ) {
        let left = merge(union(&merge(union(&a, &b), mark, &members), &c), mark, &members);
        let right = merge(union(&a, &merge(union(&b, &c), mark, &members)), mark, &members);
        prop_assert_eq!(left, right);
    }

    #[test]
    fn merge_is_idempotent(
        a in items(), mark in prop::option::of(timestamp()), members in members(),
    ) {
        let once = merge(a, mark, &members);
        prop_assert_eq!(merge(once.clone(), mark, &members), once.clone());
        prop_assert_eq!(merge(union(&once, &once), mark, &members), once);
    }

    #[test]
    fn merging_truncated_results_equals_merging_everything(
        parts in prop::collection::vec(items(), 1..5), mark in prop::option::of(timestamp()),
        members in members(),
    ) {
        let stepwise = parts.iter().fold(Vec::new(), |history, part| {
            merge(union(&history, part), mark, &members)
        });
        prop_assert_eq!(stepwise, merge(parts.concat(), mark, &members));
    }

    /// Replicas may learn about a clear before or after the items it covers.
    #[test]
    fn a_late_clear_equals_an_early_clear(
        a in items(), b in items(), mark in timestamp(), members in members(),
    ) {
        let late = merge(union(&merge(union(&a, &b), None, &members), &[]), Some(mark), &members);
        let early = merge(union(&merge(a, Some(mark), &members), &b), Some(mark), &members);
        prop_assert_eq!(late, early);
    }

    #[test]
    fn only_members_leave_a_trace(
        a in items(), mark in prop::option::of(timestamp()), members in members(),
    ) {
        let merged = merge(a.clone(), mark, &members);
        prop_assert!(merged.iter().all(|item| members.contains(&item.origin.as_bytes()[0])));
        let mut allowed = a;
        allowed.retain(|item| members.contains(&item.origin.as_bytes()[0]));
        prop_assert_eq!(merged, merge(allowed, mark, &members));
    }
}
