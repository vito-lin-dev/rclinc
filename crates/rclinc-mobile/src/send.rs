//! Sends what the user has chosen in another app or in the clipboard. Nothing is ever sent
//! without that (D87).

use std::{path::Path, time::Duration};

use rclinc_client::{Client, GroupReport, StatusReport};
use rclinc_core::{ClipText, Command, Direction, MAX_TEXT_BYTES};
use rclinc_ui_model::Outcome;
use tokio::time::{interval, timeout};

use crate::clipboard::Board;

/// Android may just have started the app, and then the node needs a moment.
const START: Duration = Duration::from_secs(15);

/// How long the user waits for a connection. What is not sent by then goes out later.
const CONNECTION: Duration = Duration::from_secs(8);

/// Something that the user wants to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parcel {
    /// What it is.
    pub content: Content,
    /// Whether the app it is from wants nobody to keep it.
    pub is_private: bool,
    /// When it was copied, in milliseconds, if it is from the clipboard.
    pub copied: Option<u64>,
}

/// See [`Parcel::content`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// A text, which may be empty.
    Text(String),
    /// The bytes of a PNG file within the limits.
    Image(Vec<u8>),
    /// An image that exceeds them.
    TooLarge,
    /// The user has decided against sending it.
    Canceled,
    /// Neither a text nor an image.
    Other,
    /// There is nothing.
    Nothing,
}

/// Whether this device has never been set up. Then there is no node either.
pub(crate) fn is_new(data_dir: &Path) -> bool {
    !["identity.key", "state"]
        .map(|file| data_dir.join(file).exists())
        .contains(&true)
}

/// Why nothing can be sent now, if there is a reason.
pub(crate) async fn refusal(client: &Client, is_private: bool) -> Option<Outcome> {
    status(client, is_private).await.err()
}

/// How things are, unless something speaks against sending anything.
async fn status(client: &Client, is_private: bool) -> Result<StatusReport, Outcome> {
    if is_new(client.data_dir()) {
        return Err(Outcome::NotSetUp);
    }
    let Some(status) = poll(START, client, |_| true).await else {
        return Err(Outcome::Failed("the node has not answered".to_owned()));
    };
    may_send(&status, is_private)?;
    Ok(status)
}

/// Sends it, and says what has become of it.
pub(crate) async fn send(client: &Client, board: &Board, parcel: Parcel) -> Outcome {
    let status = match status(client, parcel.is_private).await {
        Ok(status) => status,
        Err(outcome) => return outcome,
    };
    match check(&status, parcel) {
        Ok(Load::Text(text)) => {
            if let Err(error) = client.execute(Command::Push(text)).await {
                return Outcome::Failed(error.to_string());
            }
        }
        Ok(Load::Image(png)) => {
            if !board.send_image(png) {
                return Outcome::Other;
            }
        }
        Err(outcome) => return outcome,
    }
    let patience = match status.members {
        // There is nobody to wait for.
        0 | 1 => Duration::ZERO,
        _ => CONNECTION,
    };
    let connected = poll(patience, client, |status| status.online > 0).await;
    connected.map_or(Outcome::Waiting, |status| Outcome::Sent(status.online))
}

/// What can be sent.
#[derive(Debug, PartialEq, Eq)]
enum Load {
    Text(ClipText),
    /// A PNG file.
    Image(Vec<u8>),
}

/// Whether anything speaks against sending this.
fn check(status: &StatusReport, parcel: Parcel) -> Result<Load, Outcome> {
    may_send(status, parcel.is_private)?;
    match parcel.content {
        Content::Text(text) if text.is_empty() => Err(Outcome::Empty),
        Content::Text(text) if text.len() > MAX_TEXT_BYTES => Err(Outcome::TooLarge),
        Content::Text(text) => Ok(Load::Text(ClipText::new(text))),
        Content::Image(_) if status.images != Some(true) => Err(Outcome::ImagesOff),
        Content::Image(png) => Ok(Load::Image(png)),
        Content::TooLarge => Err(Outcome::ImageTooLarge),
        Content::Canceled => Err(Outcome::Canceled),
        Content::Other => Err(Outcome::Other),
        Content::Nothing => Err(Outcome::Empty),
    }
}

/// Whether anything speaks against sending at all.
fn may_send(status: &StatusReport, is_private: bool) -> Result<(), Outcome> {
    if status.group != GroupReport::Member {
        return Err(Outcome::NotSetUp);
    }
    if is_private {
        return Err(Outcome::Private);
    }
    if status.pause.is_some() {
        return Err(Outcome::Paused);
    }
    if status.direction == Direction::ReceiveOnly {
        return Err(Outcome::ReceiveOnly);
    }
    Ok(())
}

/// Asks until the answer fits, or gives up.
async fn poll(
    patience: Duration,
    client: &Client,
    fits: impl Fn(&StatusReport) -> bool,
) -> Option<StatusReport> {
    let asking = async {
        let mut ticks = interval(Duration::from_millis(100));
        loop {
            ticks.tick().await;
            if let Ok(status) = client.status().await
                && fits(&status)
            {
                return status;
            }
        }
    };
    timeout(patience, asking).await.ok()
}

#[cfg(test)]
mod tests {
    use rclinc_core::{DeviceName, Pause};
    use rclinc_ui_model::{Language, Platform, samples::Samples};

    use super::*;

    fn status() -> StatusReport {
        let samples = Samples {
            language: Language::English,
            platform: Platform::Android,
            name: DeviceName::new("one").unwrap(),
            texts: Vec::new(),
            reason: String::new(),
        };
        samples.diagnosis("program").status
    }

    fn parcel(content: Content) -> Parcel {
        Parcel {
            content,
            is_private: false,
            copied: None,
        }
    }

    fn text(text: &str) -> Parcel {
        parcel(Content::Text(text.to_owned()))
    }

    #[test]
    fn only_what_may_be_shared_is_sent() {
        let status = status();
        assert!(check(&status, text("one")).is_ok());
        let long = "x".repeat(MAX_TEXT_BYTES);
        assert!(check(&status, text(&long)).is_ok());
        let private = Parcel {
            is_private: true,
            ..text("secret")
        };
        for (parcel, outcome) in [
            (private, Outcome::Private),
            (text(""), Outcome::Empty),
            (parcel(Content::Nothing), Outcome::Empty),
            (parcel(Content::Other), Outcome::Other),
            (parcel(Content::TooLarge), Outcome::ImageTooLarge),
            (parcel(Content::Canceled), Outcome::Canceled),
            (text(&(long + "x")), Outcome::TooLarge),
        ] {
            assert_eq!(check(&status, parcel), Err(outcome));
        }
    }

    #[test]
    fn images_are_only_sent_if_the_user_shares_them() {
        let image = || parcel(Content::Image(vec![1]));
        let mut status = status();
        status.images = Some(true);
        assert_eq!(check(&status, image()), Ok(Load::Image(vec![1])));
        status.images = Some(false);
        assert_eq!(check(&status, image()), Err(Outcome::ImagesOff));
    }

    #[test]
    fn nothing_is_sent_against_the_settings() {
        let mut paused = status();
        paused.pause = Some(Pause { until: None });
        let mut receives = status();
        receives.direction = Direction::ReceiveOnly;
        let [mut stranger, mut removed] = [status(), status()];
        stranger.group = GroupReport::None;
        removed.group = GroupReport::Revoked;
        for (status, outcome) in [
            (paused, Outcome::Paused),
            (receives, Outcome::ReceiveOnly),
            (stranger, Outcome::NotSetUp),
            (removed, Outcome::NotSetUp),
        ] {
            assert_eq!(check(&status, text("one")), Err(outcome));
        }
    }
}
