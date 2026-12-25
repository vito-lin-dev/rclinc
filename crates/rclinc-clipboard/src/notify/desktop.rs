//! Notifications on Linux, as described in the Desktop Notifications Specification:
//! <https://specifications.freedesktop.org/notification-spec/latest/>

use std::collections::HashMap;
#[cfg(target_os = "linux")]
use std::time::Duration;

use zbus::{Connection, Variant};

use super::Notice;

/// How long the desktop may take.
#[cfg(target_os = "linux")]
const PATIENCE: Duration = Duration::from_secs(5);

/// Values of the hint `urgency`.
const NORMAL: u8 = 1;
const CRITICAL: u8 = 2;

#[zbus::proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
trait Notifications {
    fn get_capabilities(&self) -> zbus::Result<Vec<String>>;

    #[allow(clippy::too_many_arguments)] // the specification wants that many
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: HashMap<&str, Variant<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<u32>;
}

/// Shows a notice and waits for the answer of the desktop.
async fn show(connection: &Connection, notice: &Notice) -> zbus::Result<()> {
    let desktop = NotificationsProxy::new(connection).await?;
    // Some desktops understand markup in the body, and only those want it escaped.
    let abilities = desktop.get_capabilities().await?;
    let body = if abilities.iter().any(|ability| ability == "body-markup") {
        without_markup(&notice.body)
    } else {
        notice.body.clone()
    };
    let urgency = if notice.urgent { CRITICAL } else { NORMAL };
    let hints = HashMap::from([("urgency", Variant::U8(urgency))]);
    let title = notice.title;
    desktop
        .notify("rclinc", 0, "", title, &body, &[], hints, -1)
        .await
        .map(drop)
}

fn without_markup(text: &str) -> String {
    let text = text.replace('&', "&amp;");
    text.replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(target_os = "linux")]
pub(super) fn send(notice: &Notice) -> Result<(), String> {
    let work = async {
        // Without autostart: a bus started just for us would have no desktop.
        let connection = Connection::session().await?;
        show(&connection, notice).await
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    match runtime.block_on(async { tokio::time::timeout(PATIENCE, work).await }) {
        Ok(result) => result.map_err(|error| error.to_string()),
        Err(_) => Err("the desktop does not answer".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        os::unix::net::UnixStream,
        sync::mpsc::{Sender, channel},
    };

    use zbus::{OwnedVariant, connection::Builder};

    use super::{
        super::tests::{ATTACK, notice},
        *,
    };

    const PATH: &str = "/org/freedesktop/Notifications";

    /// A desktop that remembers what it should show.
    struct Desktop {
        markup: bool,
        shown: Sender<(String, String, Vec<String>, Option<u8>)>,
    }

    #[zbus::interface(name = "org.freedesktop.Notifications")]
    impl Desktop {
        fn get_capabilities(&self) -> Vec<String> {
            let markup = self.markup.then_some("body-markup");
            ["body"]
                .into_iter()
                .chain(markup)
                .map(str::to_owned)
                .collect()
        }

        #[allow(clippy::too_many_arguments)] // the specification wants that many
        fn notify(
            &self,
            app_name: &str,
            _replaces_id: u32,
            _app_icon: &str,
            summary: &str,
            body: &str,
            actions: Vec<String>,
            hints: HashMap<String, OwnedVariant>,
            _expire_timeout: i32,
        ) -> u32 {
            assert_eq!(app_name, "rclinc");
            let urgency = hints
                .get("urgency")
                .and_then(|value| u8::try_from(value).ok());
            let shown = (summary.to_owned(), body.to_owned(), actions, urgency);
            self.shown.send(shown).unwrap();
            7
        }
    }

    #[tokio::test]
    async fn invariant_s19_the_desktop_gets_names_as_plain_text() {
        for markup in [false, true] {
            let (shown, notices) = channel();
            let (server, client) = UnixStream::pair().unwrap();
            let server = Builder::unix_stream(server)
                .server(zbus::Guid::generate())
                .p2p()
                .serve_at(PATH, Desktop { markup, shown })
                .build();
            let client = Builder::unix_stream(client).p2p().build();
            let (_server, client) = tokio::try_join!(server, client).unwrap();
            let mut notice = notice();
            show(&client, &notice).await.unwrap();
            let (summary, body, actions, urgency) = notices.try_recv().unwrap();
            assert_eq!(summary, notice.title);
            assert!(actions.is_empty());
            assert_eq!(urgency, Some(NORMAL));
            if markup {
                assert!(!body.contains(['<', '>']), "{body}");
                let text = body.replace("&lt;", "<").replace("&gt;", ">");
                assert!(text.replace("&amp;", "&").contains(ATTACK), "{body}");
            } else {
                assert_eq!(body, notice.body);
            }
            notice.urgent = true;
            show(&client, &notice).await.unwrap();
            assert_eq!(notices.try_recv().unwrap().3, Some(CRITICAL));
        }
    }

    /// The whole way over the bus of the session. The CI runs it below
    /// `dbus-run-session`, where nobody else shows notifications.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    #[ignore = "takes the place of the desktop on the session bus"]
    async fn a_notice_travels_over_the_session_bus() {
        assert!(
            std::env::var_os("RCLINC_REAL_NOTIFICATIONS").is_some(),
            "only for a bus without a desktop, see .github/workflows/ci.yml"
        );
        let (shown, notices) = channel();
        let markup = false;
        let _desktop = Builder::session()
            .name("org.freedesktop.Notifications")
            .serve_at(PATH, Desktop { markup, shown })
            .build()
            .await
            .unwrap();
        let notice = notice();
        let expected = notice.body.clone();
        let sent = tokio::task::spawn_blocking(move || send(&notice)).await;
        assert_eq!(sent.unwrap(), Ok(()));
        let (summary, body, ..) = notices.try_recv().unwrap();
        println!("received: {summary:?} {body:?}");
        assert_eq!((summary.as_str(), body), ("New device", expected));
    }
}
