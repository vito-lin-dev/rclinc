//! Sends what the user has chosen in another app or in the clipboard. Nothing is ever sent
//! without that (D87).

use std::{path::Path, time::Duration};

use rclinc_client::{Client, GroupReport, StatusReport};
use rclinc_core::{ClipText, Command, Direction, MAX_TEXT_BYTES};
use rclinc_ui_model::Outcome;
use tokio::time::{interval, timeout};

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

/// Sends it, and says what has become of it.
pub(crate) async fn send(client: &Client, parcel: Parcel) -> Outcome {
    if is_new(client.data_dir()) {
        return Outcome::NotSetUp;
    }
    let Some(status) = poll(START, client, |_| true).await else {
        return Outcome::Failed("the node has not answered".to_owned());
    };
    let text = match check(&status, parcel) {
        Ok(text) => text,
        Err(outcome) => return outcome,
    };
    if let Err(error) = client.execute(Command::Push(text)).await {
        return Outcome::Failed(error.to_string());
    }
    let patience = match status.members {
        // There is nobody to wait for.
        0 | 1 => Duration::ZERO,
        _ => CONNECTION,
    };
    let connected = poll(patience, client, |status| status.online > 0).await;
    connected.map_or(Outcome::Waiting, |status| Outcome::Sent(status.online))
}

/// Whether anything speaks against sending this.
fn check(status: &StatusReport, parcel: Parcel) -> Result<ClipText, Outcome> {
    if status.group != GroupReport::Member {
        return Err(Outcome::NotSetUp);
    }
    if parcel.is_private {
        return Err(Outcome::Private);
    }
    let text = match parcel.content {
        Content::Text(text) if !text.is_empty() => text,
        Content::Text(_) | Content::Nothing => return Err(Outcome::Empty),
        Content::Other => return Err(Outcome::Other),
    };
    if text.len() > MAX_TEXT_BYTES {
        return Err(Outcome::TooLarge);
    }
    if status.pause.is_some() {
        return Err(Outcome::Paused);
    }
    if status.direction == Direction::ReceiveOnly {
        return Err(Outcome::ReceiveOnly);
    }
    Ok(ClipText::new(text))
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
            (text(&(long + "x")), Outcome::TooLarge),
        ] {
            assert_eq!(check(&status, parcel), Err(outcome));
        }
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
