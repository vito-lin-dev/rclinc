//! The member list depends on the set of records and on nothing else.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use proptest::prelude::*;
use rclinc_core::{DeviceKey, DeviceName, LamportTs, Membership, Record};

const DEVICES: u8 = 6;

fn key(n: u8) -> DeviceKey {
    DeviceKey::from_bytes(&[n + 1; 32])
}

fn ts(counter: u64, device: u8) -> LamportTs {
    LamportTs {
        counter,
        device: key(device).id(),
    }
}

fn name(n: u8) -> DeviceName {
    DeviceName::new(format!("device {n}")).unwrap()
}

/// Joins and revocations between arbitrary devices, valid or not. Device 0
/// founds the group.
fn records() -> impl Strategy<Value = Vec<Record>> {
    let record = (0..DEVICES, 0..DEVICES, 2u64..50, prop::bool::weighted(0.3)).prop_filter_map(
        "a second genesis",
        |(signer, device, counter, revoke)| {
            let (key, target, ts) = (key(signer), key(device).id(), ts(counter, signer));
            if revoke {
                Some(Record::revoke(&key, target, ts))
            } else if signer != device {
                Some(Record::join(&key, target, name(device), ts))
            } else {
                None
            }
        },
    );
    prop::collection::vec(record, 0..25).prop_map(|mut records| {
        records.push(Record::genesis(&key(0), name(0), ts(1, 0)));
        records
    })
}

/// Merges the records in the given batches.
fn merged(records: &[Record], batch: usize) -> Membership {
    let mut membership = Membership::default();
    for batch in records.chunks(batch) {
        membership.merge(batch.to_vec()).unwrap();
    }
    membership
}

fn records_and_permutation() -> impl Strategy<Value = (Vec<Record>, Vec<Record>)> {
    records().prop_flat_map(|records| (Just(records.clone()), Just(records).prop_shuffle()))
}

proptest! {
    #[test]
    fn any_order_yields_the_same_members(
        (records, shuffled) in records_and_permutation(), batch in 1usize..8,
    ) {
        let expected = merged(&records, records.len());
        let actual = merged(&shuffled, batch);
        prop_assert_eq!(expected.digest(), actual.digest());
        prop_assert_eq!(expected, actual);
    }

    #[test]
    fn invariant_s4_revoked_devices_never_become_members_again(
        (records, later) in records_and_permutation(), revoked in 0..DEVICES, batch in 1usize..8,
    ) {
        let target = key(revoked).id();
        let mut membership = merged(&records, records.len());
        membership.merge([Record::revoke(&key(0), target, ts(60, 0))]).unwrap();
        prop_assert!(!membership.is_member(&target));

        // Neither known records nor fresh ones bring the device back, at any
        // point in between.
        let fresh = (0..DEVICES).filter(|n| *n != revoked)
            .map(|n| Record::join(&key(n), target, name(revoked), ts(70, n)));
        let later: Vec<_> = later.into_iter().chain(fresh).collect();
        for batch in later.chunks(batch) {
            membership.merge(batch.to_vec()).unwrap();
            prop_assert!(!membership.is_member(&target));
        }

        // The same holds if the revocation arrives in the middle.
        let mut other = merged(&later, batch);
        other.merge([Record::revoke(&key(0), target, ts(60, 0))]).unwrap();
        prop_assert!(!other.is_member(&target));
    }
}
