//! Programs that want to know when something changes.
//!
//! The daemon never waits for them. Whoever does not keep up is cut off, and can ask for
//! the state and subscribe again.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rclinc_client::Topic;
use tokio::sync::{mpsc, oneshot};

/// No more than this many at the same time. One graphical interface needs one.
pub(crate) const MAX_SUBSCRIBERS: usize = 8;

/// So many announcements wait for a client that does not read them.
const QUEUE_LENGTH: usize = 64;

#[derive(Debug)]
struct Subscriber {
    number: u64,
    /// Whether it shows notifications.
    notifies: bool,
    topics: mpsc::Sender<Topic>,
    /// Tells the connection when this subscriber is dropped.
    _present: oneshot::Sender<()>,
}

#[derive(Debug, Default)]
struct List {
    subscribers: Vec<Subscriber>,
    /// How many there have been so far.
    count: u64,
    /// How many events there have been.
    events: u64,
    /// Whether the daemon has ended.
    closed: bool,
}

/// All of them. Clones share the list.
#[derive(Debug, Clone, Default)]
pub struct Subscribers(Arc<Mutex<List>>);

/// What one subscriber still has to be told. It is no subscriber any more once this is
/// dropped.
#[derive(Debug)]
pub struct Queue {
    number: u64,
    events: u64,
    topics: mpsc::Receiver<Topic>,
    cut_off: Option<oneshot::Receiver<()>>,
    subscribers: Subscribers,
}

impl Subscribers {
    fn list(&self) -> MutexGuard<'_, List> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns nothing if there are too many.
    pub fn add(&self, notifies: bool) -> Option<Queue> {
        let mut list = self.list();
        if list.closed || list.subscribers.len() >= MAX_SUBSCRIBERS {
            return None;
        }
        list.count += 1;
        let (number, events) = (list.count, list.events);
        let (sender, topics) = mpsc::channel(QUEUE_LENGTH);
        let (present, cut_off) = oneshot::channel();
        list.subscribers.push(Subscriber {
            number,
            notifies,
            topics: sender,
            _present: present,
        });
        Some(Queue {
            number,
            events,
            topics,
            cut_off: Some(cut_off),
            subscribers: self.clone(),
        })
    }

    /// Counts an event, and says whether a subscriber tells the user about it. Every event is
    /// either counted before somebody subscribes, or left to that subscriber.
    pub(crate) fn takes_event(&self, number: u64) -> bool {
        let mut list = self.list();
        list.events = number + 1;
        list.subscribers.iter().any(|it| it.notifies)
    }

    /// From now on, the daemon shows the notifications itself.
    pub(crate) fn nobody_notifies(&self) {
        let mut list = self.list();
        list.subscribers
            .iter_mut()
            .for_each(|it| it.notifies = false);
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.list().subscribers.is_empty()
    }

    /// Lets everybody go for good. Their connections would keep each other alive otherwise.
    pub(crate) fn close(&self) {
        let mut list = self.list();
        list.closed = true;
        list.subscribers.clear();
    }

    /// Tells everybody, and cuts off those whose queue is full. Never waits.
    pub(crate) fn announce(&self, topic: Topic) {
        let keeps_up = |subscriber: &mut Subscriber| subscriber.topics.try_send(topic).is_ok();
        self.list().subscribers.retain_mut(keeps_up);
    }
}

impl Queue {
    /// How many events there had been before.
    pub fn events(&self) -> u64 {
        self.events
    }

    /// The next announcement.
    pub async fn next(&mut self) -> Option<Topic> {
        self.topics.recv().await
    }

    /// Completes when this subscriber is cut off. Can be asked for once.
    pub fn cut_off(&mut self) -> impl Future<Output = ()> + Unpin + use<> {
        let cut_off = self.cut_off.take();
        Box::pin(async move {
            if let Some(cut_off) = cut_off {
                let _ = cut_off.await;
            }
        })
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        let mut list = self.subscribers.list();
        list.subscribers.retain(|it| it.number != self.number);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn whoever_does_not_keep_up_is_cut_off_and_the_others_stay() {
        let subscribers = Subscribers::default();
        let (mut slow, mut fast) = (
            subscribers.add(false).unwrap(),
            subscribers.add(false).unwrap(),
        );
        let cut_off = slow.cut_off();
        for _ in 0..QUEUE_LENGTH {
            subscribers.announce(Topic::History);
            assert_eq!(fast.next().await, Some(Topic::History));
        }
        assert_eq!(subscribers.list().subscribers.len(), 2);
        subscribers.announce(Topic::Sync);
        assert_eq!(fast.next().await, Some(Topic::Sync));
        assert_eq!(subscribers.list().subscribers.len(), 1);
        cut_off.await;
    }

    #[test]
    fn there_is_room_again_when_somebody_leaves() {
        let subscribers = Subscribers::default();
        let mut queues: Vec<_> = (0..MAX_SUBSCRIBERS)
            .map(|_| subscribers.add(false).unwrap())
            .collect();
        assert!(subscribers.add(false).is_none());
        queues.pop();
        assert!(subscribers.add(false).is_some());
        queues.clear();
        assert!(subscribers.is_empty());
        subscribers.close();
        assert!(subscribers.add(false).is_none());
    }
}
