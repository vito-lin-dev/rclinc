//! Only one graphical interface for each data directory.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::time::Duration;

use rclinc_clipboard::platform::connect_control;
use rclinc_gui::{Instance, Wish, claim, quit};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::timeout,
};

#[tokio::test]
async fn the_second_one_brings_the_first_one_to_the_front() {
    let directory = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let Instance::First(first) = claim(directory.path(), "1").await.unwrap() else {
        panic!("somebody else is there");
    };
    for _ in 0..2 {
        let (visit, second) = tokio::join!(
            timeout(Duration::from_secs(10), first.next_visit()),
            claim(directory.path(), "1")
        );
        assert_eq!(visit.unwrap().unwrap(), Wish::Open);
        assert!(matches!(second.unwrap(), Instance::Second));
    }
    let other = claim(elsewhere.path(), "1").await.unwrap();
    assert!(matches!(other, Instance::First(_)));

    drop(first);
    let next = claim(directory.path(), "1").await.unwrap();
    assert!(matches!(next, Instance::First(_)));
}

#[tokio::test]
async fn an_installer_can_end_the_one_that_is_open() {
    let directory = tempfile::tempdir().unwrap();
    let nobody = directory.path().join("nobody");
    quit(&nobody).await.unwrap();
    assert!(!nobody.exists());

    let Instance::First(first) = claim(directory.path(), "1").await.unwrap() else {
        panic!("somebody else is there");
    };
    let end = async {
        assert_eq!(first.next_visit().await.unwrap(), Wish::Quit);
        drop(first);
    };
    let ((), result) = tokio::join!(end, quit(directory.path()));
    result.unwrap();
    quit(directory.path()).await.unwrap();
    let next = claim(directory.path(), "1").await.unwrap();
    assert!(matches!(next, Instance::First(_)));
}

/// Whoever opens a new version wants that one, and not the window of the old one. The older
/// one may be from before 0.1.1 and not know what this is about.
#[tokio::test]
async fn another_version_takes_the_place_of_the_first_one() {
    for older in ["0.1.1 (aaaaaaa)", ""] {
        let directory = tempfile::tempdir().unwrap();
        let Instance::First(first) = claim(directory.path(), older).await.unwrap() else {
            panic!("somebody else is there");
        };
        let end = async {
            let mut wishes = Vec::new();
            while wishes.last() != Some(&Wish::Quit) {
                wishes.push(first.next_visit().await.unwrap());
            }
            drop(first);
            wishes
        };
        let newer = claim(directory.path(), "0.1.1 (bbbbbbb)");
        let (wishes, newer) = tokio::join!(end, newer);
        assert!(matches!(newer.unwrap(), Instance::First(_)));
        // One that does not know the question shows its window for a moment.
        let expected: &[Wish] = match older {
            "" => &[Wish::Open, Wish::Quit],
            _ => &[Wish::Quit],
        };
        assert_eq!(wishes, expected);
    }
}

/// The old one does not know the question about versions, and opens nothing but the window.
#[tokio::test]
async fn an_older_version_started_later_gets_the_window_of_this_one() {
    let directory = tempfile::tempdir().unwrap();
    let Instance::First(first) = claim(directory.path(), "1").await.unwrap() else {
        panic!("somebody else is there");
    };
    let older = async {
        let mut stream = connect_control(directory.path()).await.unwrap();
        stream.write_u8(0).await.unwrap();
        stream.flush().await.unwrap();
        stream.read_u8().await.unwrap()
    };
    let (wish, answer) = tokio::join!(first.next_visit(), older);
    assert_eq!((wish.unwrap(), answer), (Wish::Open, 1));
}
