//! The shared history, defined as a pure function of a set of items.

use std::{cmp::Ordering, collections::HashSet};

use crate::{ContentHash, DeviceId, Item, LamportTs};

/// Number of entries every device keeps.
pub const HISTORY_LEN: usize = 10;

/// What the rules of the history need to know about an item, in either version of the protocol.
pub trait Entry: Clone {
    /// Its position in the shared order.
    fn ts(&self) -> LamportTs;
    /// The device it was copied on.
    fn origin(&self) -> DeviceId;
    /// Hash of its content.
    fn hash(&self) -> ContentHash;

    /// Older or newer. Only the same item is equal, so that every device ends with the same
    /// history even if one of them sends two variants of an item.
    fn compare(&self, other: &Self) -> Ordering {
        (self.ts(), self.hash()).cmp(&(other.ts(), other.hash()))
    }
}

impl Entry for Item {
    fn ts(&self) -> LamportTs {
        self.ts
    }

    fn origin(&self) -> DeviceId {
        self.origin
    }

    fn hash(&self) -> ContentHash {
        self.hash
    }
}

/// Reduces any collection of items to the history it represents, newest first:
///
/// 1. drop items whose origin is not a member,
/// 2. drop items at or below `cleared_up_to`,
/// 3. keep only the newest item per content hash,
/// 4. keep the [`HISTORY_LEN`] newest.
///
/// Because the result depends only on the set of items, replicas that saw the
/// same items and know the same members agree on the history no matter how those
/// items arrived. The hash takes part in the sort so that this also holds if a
/// faulty device uses one timestamp for two texts.
pub fn merge_items<E: Entry>(
    items: impl IntoIterator<Item = E>,
    cleared_up_to: Option<LamportTs>,
    is_member: impl Fn(&DeviceId) -> bool,
) -> Vec<E> {
    let mut items: Vec<E> = items
        .into_iter()
        .filter(|item| is_member(&item.origin()))
        .filter(|item| Some(item.ts()) > cleared_up_to)
        .collect();
    items.sort_by(|a, b| b.compare(a));

    let mut seen = HashSet::new();
    items.retain(|item| seen.insert(item.hash()));
    items.truncate(HISTORY_LEN);
    items
}

/// The history of this device together with its clear mark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History<E = Item> {
    items: Vec<E>,
    cleared_up_to: Option<LamportTs>,
}

impl<E: Entry> Default for History<E> {
    fn default() -> Self {
        Self::new(None)
    }
}

impl<E: Entry> History<E> {
    /// An empty history that keeps ignoring everything already cleared.
    pub fn new(cleared_up_to: Option<LamportTs>) -> Self {
        Self {
            items: Vec::new(),
            cleared_up_to,
        }
    }

    /// The entries, newest first.
    pub fn items(&self) -> &[E] {
        &self.items
    }

    /// The newest entry, which is the current clipboard content.
    pub fn top(&self) -> Option<&E> {
        self.items.first()
    }

    /// Hash of the newest entry.
    pub fn top_hash(&self) -> Option<ContentHash> {
        self.top().map(Entry::hash)
    }

    /// Everything at or below this timestamp has been cleared.
    pub fn cleared_up_to(&self) -> Option<LamportTs> {
        self.cleared_up_to
    }

    /// Merges `incoming` and returns the items that are new in the history.
    pub fn merge(&mut self, incoming: Vec<E>, is_member: impl Fn(&DeviceId) -> bool) -> Vec<E> {
        let known: HashSet<_> = self.items.iter().map(|i| (i.ts(), i.hash())).collect();
        let current = std::mem::take(&mut self.items);
        let all = current.into_iter().chain(incoming);
        self.items = merge_items(all, self.cleared_up_to, is_member);
        self.items
            .iter()
            .filter(|item| !known.contains(&(item.ts(), item.hash())))
            .cloned()
            .collect()
    }

    /// Drops the items of devices that are no longer members.
    pub fn retain_members(&mut self, is_member: impl Fn(&DeviceId) -> bool) {
        self.items.retain(|item| is_member(&item.origin()));
    }

    /// Raises the clear mark to `up_to`. Returns whether the mark moved.
    pub fn clear(&mut self, up_to: LamportTs) -> bool {
        if Some(up_to) <= self.cleared_up_to {
            return false;
        }
        self.cleared_up_to = Some(up_to);
        self.items.retain(|item| item.ts() > up_to);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClipText, DeviceId};

    fn ts(counter: u64, device: u8) -> LamportTs {
        LamportTs {
            counter,
            device: DeviceId::from_bytes([device; 32]),
        }
    }

    fn item(counter: u64, device: u8, text: &str) -> Item {
        Item::new(ts(counter, device), ClipText::new(text))
    }

    fn everyone(_: &DeviceId) -> bool {
        true
    }

    fn texts(history: &History) -> Vec<&str> {
        history.items().iter().map(|i| i.text.as_str()).collect()
    }

    fn numbered(count: u64) -> History {
        let mut history = History::default();
        history.merge(
            (1..=count).map(|n| item(n, 1, &n.to_string())).collect(),
            everyone,
        );
        history
    }

    #[test]
    fn keeps_at_most_ten_items() {
        for (count, expected) in [(0, 0), (1, 1), (10, 10), (11, 10)] {
            assert_eq!(numbered(count).items().len(), expected);
        }
        assert_eq!(numbered(11).items()[9].text.as_str(), "2");
    }

    #[test]
    fn repeated_content_moves_to_the_top() {
        let mut history = numbered(3);
        let added = history.merge(vec![item(4, 2, "1")], everyone);
        assert_eq!(texts(&history), ["1", "3", "2"]);
        assert_eq!(added.len(), 1);
    }

    #[test]
    fn older_copy_of_known_content_changes_nothing() {
        let mut history = numbered(3);
        assert!(history.merge(vec![item(1, 2, "3")], everyone).is_empty());
        assert_eq!(texts(&history), ["3", "2", "1"]);
    }

    #[test]
    fn equal_counters_are_ordered_by_device() {
        let mut history = History::default();
        history.merge(vec![item(1, 1, "low"), item(1, 2, "high")], everyone);
        assert_eq!(texts(&history), ["high", "low"]);
    }

    #[test]
    fn clearing_removes_everything_up_to_and_including_the_mark() {
        let mut history = numbered(5);
        assert!(history.clear(ts(3, 1)));
        assert_eq!(texts(&history), ["5", "4"]);
        assert!(!history.clear(ts(2, 1)), "the mark never moves back");
        assert!(history.merge(vec![item(3, 1, "3")], everyone).is_empty());
        assert_eq!(texts(&history), ["5", "4"]);
    }

    #[test]
    fn only_items_of_members_are_kept() {
        let first = |id: &DeviceId| *id == ts(0, 1).device;
        let mut history = History::default();
        let added = history.merge(vec![item(1, 1, "a"), item(2, 2, "b")], first);
        assert_eq!(added.len(), 1);
        assert_eq!(texts(&history), ["a"]);

        history.merge(vec![item(2, 2, "b")], everyone);
        assert_eq!(texts(&history), ["b", "a"]);
        history.retain_members(first);
        assert_eq!(texts(&history), ["a"]);
    }
}
