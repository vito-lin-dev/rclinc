//! Only one graphical interface for each data directory.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::time::Duration;

use rclinc_gui::{Instance, Wish, claim, quit};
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
        assert_eq!(visit.unwrap().unwrap(), Wish::Open);
        assert!(matches!(second.unwrap(), Instance::Second));
    }
    let other = claim(elsewhere.path()).await.unwrap();
    assert!(matches!(other, Instance::First(_)));

    drop(first);
    let next = claim(directory.path()).await.unwrap();
    assert!(matches!(next, Instance::First(_)));
}

#[tokio::test]
async fn an_installer_can_end_the_one_that_is_open() {
    let directory = tempfile::tempdir().unwrap();
    let nobody = directory.path().join("nobody");
    quit(&nobody).await.unwrap();
    assert!(!nobody.exists());

    let Instance::First(first) = claim(directory.path()).await.unwrap() else {
        panic!("somebody else is there");
    };
    let end = async {
        assert_eq!(first.next_visit().await.unwrap(), Wish::Quit);
        drop(first);
    };
    let ((), result) = tokio::join!(end, quit(directory.path()));
    result.unwrap();
    quit(directory.path()).await.unwrap();
    let next = claim(directory.path()).await.unwrap();
    assert!(matches!(next, Instance::First(_)));
}
