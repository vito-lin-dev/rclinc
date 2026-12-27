//! Only one graphical interface for each data directory.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::time::Duration;

use rclinc_gui::{Instance, claim};
use tokio::time::timeout;

#[tokio::test]
async fn the_second_one_brings_the_first_one_to_the_front() {
    let directory = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let Instance::First(first) = claim(directory.path()).await.unwrap() else {
        panic!("somebody else is there");
    };
    for _ in 0..2 {
        let (visit, second) = tokio::join!(
            timeout(Duration::from_secs(10), first.next_visit()),
            claim(directory.path())
        );
        assert!(visit.is_ok());
        assert!(matches!(second.unwrap(), Instance::Second));
    }
    let other = claim(elsewhere.path()).await.unwrap();
    assert!(matches!(other, Instance::First(_)));

    drop(first);
    let next = claim(directory.path()).await.unwrap();
    assert!(matches!(next, Instance::First(_)));
}
