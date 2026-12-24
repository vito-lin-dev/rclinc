//! Who belongs to the group, derived from a grow-only set of signed records.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{DeviceId, DeviceName, LamportTs, MembershipDigest, Record, Statement};

/// Largest number of membership records a group may accumulate.
pub const MAX_RECORDS: usize = 1024;

/// Why a whole batch of records was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MembershipError {
    /// The records found more than one group, or none at all.
    #[error("the records belong to a different group")]
    DifferentGroup,
    /// The union would exceed [`MAX_RECORDS`].
    #[error("the group has too many membership records")]
    TooManyRecords,
    /// The records do not make the expected devices members.
    #[error("the records do not include this device as a member")]
    NotIncluded,
}

/// How a device came to be part of the group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// Name given when it was added.
    pub name: DeviceName,
    /// The member that added it; the device itself for the group's founder.
    pub introducer: DeviceId,
    /// Logical time of the join.
    pub joined: LamportTs,
}

/// A device that became revoked, and by whom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Revocation {
    /// The device that is no longer a member.
    pub device: DeviceId,
    /// The member that revoked it.
    pub issuer: DeviceId,
}

/// Effect of merging a batch of records.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MembershipChange {
    /// Whether the record set grew at all.
    pub changed: bool,
    /// Devices that now have a valid join record and had none before.
    pub joined: Vec<DeviceId>,
    /// Devices that are now revoked and were not before.
    pub revoked: Vec<Revocation>,
    /// Records dropped because their signature does not verify.
    pub rejected: usize,
}

/// What the record set means. Recomputed whenever the set changes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct View {
    /// Devices with a valid join record, revoked ones included.
    joined: BTreeMap<DeviceId, Member>,
    /// Revoked devices and the issuer of their earliest valid revocation.
    revoked: BTreeMap<DeviceId, DeviceId>,
}

/// The membership records known to this device.
///
/// Records are only ever added. The member list is a pure function of the
/// set, so devices holding the same records agree on the members:
///
/// * a join is valid if its introducer has a valid join, back to the genesis,
/// * a revocation is valid if its issuer has a valid join,
/// * members are the joined devices without a valid revocation.
///
/// Later revocation of an introducer or issuer deliberately does not undo its
/// earlier records. Correctly signed records whose introducer is still unknown
/// are kept, because the missing link may arrive later.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Membership {
    records: BTreeSet<Record>,
    view: View,
}

impl Membership {
    /// Merges `incoming`. Records that fail verification are dropped one by
    /// one; an error refuses the whole batch and leaves the set untouched.
    pub fn merge(
        &mut self,
        incoming: impl IntoIterator<Item = Record>,
    ) -> Result<MembershipChange, MembershipError> {
        let mut change = MembershipChange::default();
        let mut records = self.records.clone();
        for record in incoming {
            if records.contains(&record) {
                continue;
            }
            if record.verify() {
                records.insert(record);
            } else {
                change.rejected += 1;
            }
        }
        if records.iter().filter(|r| r.is_genesis()).count() > 1 {
            return Err(MembershipError::DifferentGroup);
        }
        if records.len() > MAX_RECORDS {
            return Err(MembershipError::TooManyRecords);
        }

        change.changed = records.len() > self.records.len();
        if change.changed {
            let view = View::of(&records);
            change.joined = view
                .joined
                .keys()
                .filter(|device| !self.view.joined.contains_key(device))
                .copied()
                .collect();
            change.revoked = view
                .revoked
                .iter()
                .filter(|(device, _)| !self.view.revoked.contains_key(device))
                .map(|(&device, &issuer)| Revocation { device, issuer })
                .collect();
            self.records = records;
            self.view = view;
        }
        Ok(change)
    }

    /// Builds the membership a joining device adopts. Every device in
    /// `expected` has to be a member according to the records.
    pub fn adopt(
        records: impl IntoIterator<Item = Record>,
        expected: &[DeviceId],
    ) -> Result<Self, MembershipError> {
        let mut membership = Self::default();
        membership.merge(records)?;
        if !membership.records.iter().any(Record::is_genesis) {
            return Err(MembershipError::DifferentGroup);
        }
        if !expected.iter().all(|device| membership.is_member(device)) {
            return Err(MembershipError::NotIncluded);
        }
        Ok(membership)
    }

    /// All records, in a canonical order.
    pub fn records(&self) -> impl Iterator<Item = &Record> {
        self.records.iter()
    }

    /// Whether `device` is currently a member.
    pub fn is_member(&self, device: &DeviceId) -> bool {
        self.view.joined.contains_key(device) && !self.is_revoked(device)
    }

    /// Whether `device` has been revoked. This is permanent.
    pub fn is_revoked(&self, device: &DeviceId) -> bool {
        self.view.revoked.contains_key(device)
    }

    /// Whether `device` has a valid join record, revoked or not.
    pub fn has_joined(&self, device: &DeviceId) -> bool {
        self.view.joined.contains_key(device)
    }

    /// How `device` joined, revoked or not.
    pub fn joined(&self, device: &DeviceId) -> Option<&Member> {
        self.view.joined.get(device)
    }

    /// Current members in id order.
    pub fn members(&self) -> impl Iterator<Item = (&DeviceId, &Member)> {
        self.view
            .joined
            .iter()
            .filter(|(device, _)| !self.is_revoked(device))
    }

    /// Members introduced by `device`, directly or through others.
    ///
    /// `keep` is left out together with everything below it: whoever orders a
    /// cascading revocation does not want to revoke itself and the devices it
    /// vouched for, even if it was once introduced by the revoked device.
    pub fn introduced_by(&self, device: &DeviceId, keep: &DeviceId) -> BTreeSet<DeviceId> {
        let mut found = BTreeSet::new();
        let mut pending = vec![*device];
        while let Some(introducer) = pending.pop() {
            for (candidate, member) in &self.view.joined {
                let is_new = candidate != device && candidate != keep;
                if member.introducer == introducer && is_new && found.insert(*candidate) {
                    pending.push(*candidate);
                }
            }
        }
        found.retain(|candidate| !self.is_revoked(candidate));
        found
    }

    /// Digest of the record set, equal exactly if two sets are equal.
    pub fn digest(&self) -> MembershipDigest {
        let mut hasher = Sha256::new();
        for record in &self.records {
            hasher.update(record.canonical_hash());
        }
        hasher.finalize().into()
    }
}

impl View {
    fn of(records: &BTreeSet<Record>) -> Self {
        let mut joined: BTreeMap<DeviceId, Member> = BTreeMap::new();
        let mut waiting: Vec<(DeviceId, Member)> = Vec::new();
        for record in records {
            if let Statement::Join {
                device,
                name,
                introducer,
                ts,
            } = record.statement()
            {
                let member = Member {
                    name: name.clone(),
                    introducer: *introducer,
                    joined: *ts,
                };
                if record.is_genesis() {
                    joined.insert(*device, member);
                } else {
                    waiting.push((*device, member));
                }
            }
        }

        // First find out who is reachable from the genesis at all.
        let founder = joined.keys().next().copied();
        let mut reachable: BTreeSet<DeviceId> = founder.into_iter().collect();
        loop {
            let before = reachable.len();
            for (device, member) in &waiting {
                if reachable.contains(&member.introducer) {
                    reachable.insert(*device);
                }
            }
            if reachable.len() == before {
                break;
            }
        }

        // Then let the earliest valid join describe each device. The sort
        // includes the name so that the choice does not depend on anything
        // but the records themselves.
        waiting.sort_by(|(_, a), (_, b)| (a.joined, &a.name).cmp(&(b.joined, &b.name)));
        for (device, member) in waiting {
            if reachable.contains(&member.introducer) {
                joined.entry(device).or_insert(member);
            }
        }

        let mut revocations: Vec<(LamportTs, DeviceId, DeviceId)> = records
            .iter()
            .filter_map(|record| match record.statement() {
                Statement::Revoke { device, issuer, ts } if joined.contains_key(issuer) => {
                    Some((*ts, *device, *issuer))
                }
                _ => None,
            })
            .collect();
        revocations.sort();
        let mut revoked = BTreeMap::new();
        for (_, device, issuer) in revocations {
            revoked.entry(device).or_insert(issuer);
        }
        Self { joined, revoked }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeviceKey;

    fn key(n: u8) -> DeviceKey {
        DeviceKey::from_bytes(&[n; 32])
    }

    fn id(n: u8) -> DeviceId {
        key(n).id()
    }

    fn name(n: u8) -> DeviceName {
        DeviceName::new(format!("device {n}")).unwrap()
    }

    fn ts(counter: u64, device: u8) -> LamportTs {
        LamportTs {
            counter,
            device: id(device),
        }
    }

    fn genesis(n: u8) -> Record {
        Record::genesis(&key(n), name(n), ts(1, n))
    }

    fn join(introducer: u8, device: u8, counter: u64) -> Record {
        let ts = ts(counter, introducer);
        Record::join(&key(introducer), id(device), name(device), ts)
    }

    fn revoke(issuer: u8, device: u8, counter: u64) -> Record {
        Record::revoke(&key(issuer), id(device), ts(counter, issuer))
    }

    fn membership(records: impl IntoIterator<Item = Record>) -> Membership {
        let mut membership = Membership::default();
        membership.merge(records).unwrap();
        membership
    }

    fn members(membership: &Membership) -> Vec<DeviceId> {
        membership.members().map(|(id, _)| *id).collect()
    }

    fn sorted(ids: impl IntoIterator<Item = u8>) -> Vec<DeviceId> {
        let set: BTreeSet<_> = ids.into_iter().map(id).collect();
        set.into_iter().collect()
    }

    #[test]
    fn members_are_traced_back_to_the_genesis() {
        let group = membership([genesis(1), join(1, 2, 2), join(2, 3, 3)]);
        assert_eq!(members(&group), sorted([1, 2, 3]));
        assert_eq!(group.joined(&id(3)).unwrap().introducer, id(2));
    }

    #[test]
    fn joins_signed_by_non_members_are_invalid() {
        let mut group = membership([genesis(1), join(8, 9, 2), join(9, 8, 3)]);
        assert_eq!(members(&group), sorted([1]));
        // The missing link makes the whole chain valid afterwards.
        let change = group.merge([join(1, 8, 4)]).unwrap();
        assert_eq!(change.joined.len(), 2);
        assert_eq!(members(&group), sorted([1, 8, 9]));
    }

    #[test]
    fn revocations_by_non_members_are_invalid() {
        let group = membership([genesis(1), join(1, 2, 2), revoke(9, 2, 3)]);
        assert_eq!(members(&group), sorted([1, 2]));
    }

    #[test]
    fn revocation_is_permanent_and_keeps_earlier_introductions() {
        let mut group = membership([genesis(1), join(1, 2, 2), join(2, 3, 3)]);
        let change = group.merge([revoke(1, 2, 4)]).unwrap();
        let expected = Revocation {
            device: id(2),
            issuer: id(1),
        };
        assert_eq!(change.revoked, [expected]);
        assert_eq!(members(&group), sorted([1, 3]));

        group.merge([join(1, 2, 5)]).unwrap();
        assert_eq!(members(&group), sorted([1, 3]));
        assert!(group.is_revoked(&id(2)));
    }

    #[test]
    fn a_device_can_revoke_itself() {
        let group = membership([genesis(1), join(1, 2, 2), revoke(1, 1, 3)]);
        assert_eq!(members(&group), sorted([2]));
    }

    #[test]
    fn records_of_another_group_are_refused_as_a_whole() {
        let mut group = membership([genesis(1), join(1, 2, 2)]);
        let before = group.clone();
        assert_eq!(
            group.merge([join(1, 3, 3), genesis(4)]),
            Err(MembershipError::DifferentGroup)
        );
        assert_eq!(group, before);
    }

    #[test]
    fn the_record_limit_is_enforced() {
        let mut group = membership([genesis(1)]);
        let joins = |from: u64, to: u64| (from..to).map(|n| join(1, 2, n));
        group.merge(joins(2, 1025)).unwrap();
        assert_eq!(group.records().count(), MAX_RECORDS);
        assert_eq!(
            group.merge(joins(2000, 2001)),
            Err(MembershipError::TooManyRecords)
        );
        assert_eq!(group.records().count(), MAX_RECORDS);
    }

    #[test]
    fn adopting_requires_a_genesis_and_the_expected_members() {
        let records = vec![genesis(1), join(1, 2, 2)];
        let adopt = |records: &[Record], ids: &[DeviceId]| {
            Membership::adopt(records.to_vec(), ids).map(|m| members(&m).len())
        };
        assert_eq!(adopt(&records, &[id(1), id(2)]), Ok(2));
        assert_eq!(adopt(&records, &[id(3)]), Err(MembershipError::NotIncluded));
        assert_eq!(
            adopt(&records[1..], &[]),
            Err(MembershipError::DifferentGroup)
        );
    }

    #[test]
    fn cascade_follows_introductions_but_spares_the_issuer() {
        let group = membership([
            genesis(1),
            join(1, 2, 2),
            join(2, 3, 3),
            join(3, 4, 4),
            join(1, 5, 5),
            join(5, 6, 6),
        ]);
        let cascade = |device, keep| {
            let found = group.introduced_by(&id(device), &id(keep));
            found.into_iter().collect::<Vec<_>>()
        };
        assert_eq!(cascade(2, 1), sorted([3, 4]));
        assert_eq!(cascade(1, 5), sorted([2, 3, 4]));
        assert_eq!(cascade(6, 1), sorted([]));
    }

    #[test]
    fn invariant_s12_tampered_records_are_dropped_entirely() {
        let original = join(1, 2, 2);
        let wire = postcard::to_stdvec(&original).unwrap();
        let mut decodable = 0;
        for position in 0..wire.len() {
            let mut bytes = wire.clone();
            bytes[position] ^= 1;
            let Ok(tampered) = postcard::from_bytes::<Record>(&bytes) else {
                continue;
            };
            decodable += 1;
            assert!(!tampered.verify(), "byte {position}");
            let mut group = membership([genesis(1)]);
            let change = group.merge([tampered]).unwrap();
            assert_eq!((change.changed, change.rejected), (false, 1));
            assert_eq!(members(&group), sorted([1]));
        }
        // Every field was reached: only the statement tag and the name length
        // can make the record undecodable.
        assert!(decodable + 2 >= wire.len(), "{decodable} of {}", wire.len());
    }

    #[test]
    fn a_timestamp_of_another_device_is_refused() {
        let record = Record::join(&key(1), id(2), name(2), ts(2, 3));
        assert!(!record.verify());
    }
}
