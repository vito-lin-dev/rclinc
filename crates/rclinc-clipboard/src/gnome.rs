//! GNOME on Wayland, with the help of a GNOME Shell extension.
//!
//! Mutter does not let programs watch the clipboard in the background, so the
//! extension in `gnome-extension/` does it inside the shell and passes changes
//! on over D-Bus. In the other direction it accepts texts and images to put into
//! the clipboard. Neither side has a method that reads the clipboard, and each
//! accepts calls only from the other one.
//!
//! An image is an argument like a text: 16 MiB are far below the 128 MiB that a D-Bus
//! message may have, and nothing of it is ever in a file.

use std::{
    cmp::Ordering,
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use rclinc_core::{ClipText, Image, ImageData, Sensitivity};
use rclinc_image::ImageError;
use tokio::{
    sync::mpsc::{UnboundedReceiver, WeakUnboundedSender},
    time::timeout,
};
use zbus::{fdo, message::Header};

use crate::{
    ClipboardChange, CopiedImage, Done, Extension, Health,
    reports::{Reports, Ticket},
};

/// The interface of the extension.
#[zbus::proxy(
    interface = "org.gnome.Shell.Extensions.Rclinc",
    default_service = "org.gnome.Shell",
    default_path = "/org/gnome/Shell/Extensions/Rclinc"
)]
pub(crate) trait Extension {
    fn write_text(&self, text: &str) -> zbus::Result<()>;
    fn write_image(&self, png: &[u8]) -> zbus::Result<()>;
    /// Whether to report images. The extension does not until it is asked to, so one that is
    /// newer than the daemon does no harm.
    fn report_images(&self, wanted: bool) -> zbus::Result<()>;
}

/// The version of the interface between this program and the extension. Both go up
/// together whenever either has to know something new.
pub(crate) const EXTENSION_VERSION: u32 = 2;

/// The first one that knows images.
const VERSION_WITH_IMAGES: u32 = 2;

/// Shown if images are wanted and the extension is too old for them.
const NEEDS_UPDATE: &str = "the GNOME Shell extension needs an update before it can handle \
                            images; afterwards, log out and in again";

/// The name of the annotation with the version of the extension.
const VERSION_ANNOTATION: &str = "\"org.rclinc.Version\"";

/// Reads the version from the description of the interface, which every object on the bus
/// has anyway. So the extension needs no further method or property (S10). The code of the
/// extension contains the same description.
pub(crate) fn extension_version(description: &str) -> Option<u32> {
    let mut elements = description.split('<');
    let element = elements.find(|element| {
        element.starts_with("annotation") && element.contains(VERSION_ANNOTATION)
    })?;
    let (_, value) = element.split_once("value=\"")?;
    value.split_once('"')?.0.parse().ok()
}

/// The first extensions had no version.
pub(crate) fn compare(version: Option<u32>) -> Extension {
    match version.unwrap_or(0).cmp(&EXTENSION_VERSION) {
        Ordering::Less => Extension::Older,
        Ordering::Equal => Extension::Fits,
        Ordering::Greater => Extension::Newer,
    }
}

/// Asks the shell which interfaces exist at the path of the extension, which does not need a
/// method of its own in the extension. `None` if it is not running.
pub(crate) async fn describe(extension: &ExtensionProxy<'_>) -> Option<String> {
    let extension = extension.inner();
    let description = timeout(PATIENCE, extension.introspect()).await.ok()?.ok()?;
    let is_ours = description.contains(extension.interface().as_str());
    is_ours.then_some(description)
}

/// How long the extension may take to answer.
const PATIENCE: Duration = Duration::from_secs(5);

/// What goes into the clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Content {
    Text(ClipText),
    Image(Image),
}

/// What the writer has to do.
#[derive(Debug)]
#[cfg_attr(test, derive(PartialEq, Eq))]
enum Job {
    Write(Content),
    /// The same for an image, and somebody wants to know when it is there.
    WriteImage(Image, Written),
    /// The extension has just been loaded and knows nothing yet.
    Greet,
}

/// What to call once an image is in the clipboard.
struct Written(Done);

impl fmt::Debug for Written {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Written")
    }
}

/// State shared by the D-Bus service, the writer and the backend handle.
struct Shared {
    reports: Reports,
    /// The change whose text the extension is reading.
    changing: Mutex<Option<Ticket>>,
    health: Mutex<Health>,
    /// The health while nothing fails.
    usual_health: Mutex<Health>,
    /// Whether images are wanted and the extension knows them.
    images: Mutex<bool>,
    /// Bus address of GNOME Shell, the only one whose calls are accepted.
    shell: Mutex<Option<String>>,
    /// The last content, if the extension did not take it. The shell unloads
    /// extensions while the screen is locked, for example.
    missed_write: Mutex<Option<Content>>,
    jobs: WeakUnboundedSender<Job>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether a call may come from GNOME Shell. On a message bus the sender is
/// filled in by the bus and cannot be forged.
fn is_from_shell(sender: Option<&str>, shell: Option<&str>) -> bool {
    match (sender, shell) {
        (Some(sender), Some(shell)) => sender == shell,
        _ => false,
    }
}

/// What the extension can call: `org.rclinc.Daemon1`.
struct Service(Arc<Shared>);

impl Shared {
    /// See [`crate::ClipboardBackend::settle`].
    fn settle(&self) {
        self.reports.settle();
        lock(&self.missed_write).take();
    }

    /// The ticket of the change that is being reported.
    fn ticket(&self) -> Ticket {
        // The clipboard has moved on; an older content must not come back.
        lock(&self.missed_write).take();
        // Older versions of the extension do not tell when they begin.
        let ticket = lock(&self.changing).take();
        ticket.unwrap_or_else(|| self.reports.begin())
    }

    /// Compares the extension with this program, before anybody calls.
    fn meet(&self, version: Option<u32>, wants_images: bool) -> Extension {
        let knows_images = version.unwrap_or(0) >= VERSION_WITH_IMAGES;
        *lock(&self.images) = wants_images && knows_images;
        if wants_images && !knows_images {
            let health = Health::Degraded(NEEDS_UPDATE.to_owned());
            *lock(&self.usual_health) = health.clone();
            *lock(&self.health) = health;
        }
        compare(version)
    }
}

impl Service {
    fn check_caller(&self, header: &Header<'_>) -> fdo::Result<()> {
        let sender = header.sender().map(|name| name.as_str());
        if is_from_shell(sender, lock(&self.0.shell).as_deref()) {
            return Ok(());
        }
        Err(fdo::Error::AccessDenied(
            "only GNOME Shell may call this".to_owned(),
        ))
    }
}

// Handled strictly in order, or an older text could overtake a newer one. This
// requires that no method waits for another D-Bus call.
#[zbus::interface(name = "org.rclinc.Daemon1", spawn = false)]
impl Service {
    /// The clipboard has changed. The extension reads it now, which can take a while.
    fn clipboard_changing(&self, #[zbus(header)] header: Header<'_>) -> fdo::Result<()> {
        self.check_caller(&header)?;
        *lock(&self.0.changing) = Some(self.0.reports.begin());
        Ok(())
    }

    /// The clipboard has new text. It is left empty if it is sensitive.
    fn clipboard_changed(
        &self,
        #[zbus(header)] header: Header<'_>,
        text: String,
        sensitive: bool,
    ) -> fdo::Result<()> {
        let text = ClipText::new(text);
        self.check_caller(&header)?;
        let sensitivity = if sensitive {
            Sensitivity::Sensitive
        } else {
            Sensitivity::NotSensitive
        };
        let change = ClipboardChange {
            text,
            image: None,
            sensitivity,
        };
        self.0.reports.finish(self.0.ticket(), change);
        Ok(())
    }

    /// The clipboard has a new image.
    fn image_changed(&self, #[zbus(header)] header: Header<'_>, png: Vec<u8>) -> fdo::Result<()> {
        let png = ImageData::new(png);
        self.check_caller(&header)?;
        let ticket = self.0.ticket();
        if !*lock(&self.0.images) {
            return Ok(());
        }
        let png = rclinc_image::settle(png);
        // It takes a while to look at a large image, and the next call must not wait.
        let shared = self.0.clone();
        let check = move || {
            if let Some(image) = CopiedImage::from_png(png) {
                shared.reports.finish(ticket, image.into_change());
            }
        };
        // Without a thread this change is lost, like any other that cannot be read.
        let _ = thread::Builder::new()
            .name("clipboard-read".to_owned())
            .spawn(check);
        Ok(())
    }

    /// There is a new image, which the extension has not read to the end.
    fn image_too_large(&self, #[zbus(header)] header: Header<'_>) -> fdo::Result<()> {
        self.check_caller(&header)?;
        let ticket = self.0.ticket();
        let image = CopiedImage::from_result(Err(ImageError::TooLarge));
        if let Some(image) = image.filter(|_| *lock(&self.0.images)) {
            self.0.reports.finish(ticket, image.into_change());
        }
        Ok(())
    }

    /// The extension was loaded, or it noticed that we are running.
    fn extension_ready(&self, #[zbus(header)] header: Header<'_>) -> fdo::Result<()> {
        self.check_caller(&header)?;
        if let Some(jobs) = self.0.jobs.upgrade() {
            let _ = jobs.send(Job::Greet);
            if let Some(missed) = lock(&self.0.missed_write).take() {
                let _ = jobs.send(Job::Write(missed));
            }
        }
        Ok(())
    }
}

/// Hands texts and images to the extension until the backend is dropped.
async fn write_contents(
    extension: ExtensionProxy<'_>,
    mut jobs: UnboundedReceiver<Job>,
    shared: &Shared,
    patience: Duration,
) {
    while let Some(job) = jobs.recv().await {
        let mut greets = false;
        let mut write = None;
        let mut tell = None;
        let mut next = Some(job);
        while let Some(job) = next {
            match job {
                Job::Greet => greets = true,
                // Only the newest content matters.
                Job::Write(content) => (write, tell) = (Some(content), None),
                Job::WriteImage(image, written) => {
                    (write, tell) = (Some(Content::Image(image)), Some(written));
                }
            }
            next = jobs.try_recv().ok();
        }
        greets &= *lock(&shared.images);
        if !greets && write.is_none() {
            continue;
        }
        let before = shared.reports.current();
        let calls = async {
            if greets {
                extension.report_images(true).await?;
            }
            match &write {
                Some(Content::Text(text)) => extension.write_text(text.as_str()).await,
                Some(Content::Image(image)) => extension.write_image(image.data().as_bytes()).await,
                None => Ok(()),
            }
        };
        let problem = match timeout(patience, calls).await {
            Ok(Ok(())) => None,
            Ok(Err(error)) => Some(format!("the GNOME Shell extension failed: {error}")),
            Err(_) => Some("the GNOME Shell extension does not answer".to_owned()),
        };
        // The extension forgets what it was reading as soon as it writes an image.
        if problem.is_none()
            && let Some(Written(written)) = tell
            && shared.reports.overtake(before)
        {
            written();
        }
        *lock(&shared.health) = match problem {
            None => lock(&shared.usual_health).clone(),
            Some(problem) => {
                // Not if the clipboard has moved on or a pause has begun.
                if write.is_some() && shared.reports.current() == before {
                    *lock(&shared.missed_write) = write;
                }
                Health::Degraded(problem)
            }
        };
    }
}

#[cfg(target_os = "linux")]
pub(crate) use session::open;

#[cfg(target_os = "linux")]
mod session {
    //! Life on the session bus.

    use tokio::{
        sync::mpsc::{UnboundedSender, unbounded_channel},
        time::{Instant, sleep},
    };
    use tokio_stream::StreamExt;
    use zbus::fdo::{DBusProxy, RequestNameFlags};

    use super::*;
    use crate::{BackendStatus, ClipboardBackend, OnChange, WriteError};

    const SERVICE_NAME: &str = "org.rclinc.Daemon1";
    const SERVICE_PATH: &str = "/org/rclinc/Daemon1";
    const SHELL_NAME: &str = "org.gnome.Shell";

    struct Gnome {
        jobs: UnboundedSender<Job>,
        shared: Arc<Shared>,
        extension: Extension,
    }

    impl Gnome {
        fn send(&self, job: Job) -> Result<(), WriteError> {
            self.jobs
                .send(job)
                .map_err(|_| WriteError("the D-Bus thread has ended".to_owned()))
        }
    }

    impl ClipboardBackend for Gnome {
        fn write(&self, text: &ClipText) -> Result<(), WriteError> {
            self.send(Job::Write(Content::Text(text.clone())))
        }

        fn handles_images(&self) -> bool {
            *lock(&self.shared.images)
        }

        fn write_image_then(&self, image: &Image, written: Done) -> Result<(), WriteError> {
            self.send(Job::WriteImage(image.clone(), Written(written)))
        }

        fn settle(&self, done: Done) {
            self.shared.settle();
            done();
        }

        fn status(&self) -> BackendStatus {
            BackendStatus {
                name: "gnome",
                health: lock(&self.shared.health).clone(),
                extension: Some(self.extension),
            }
        }
    }

    /// Fails if the extension does not show up within a few seconds.
    pub(crate) fn open(
        on_change: OnChange,
        images: bool,
    ) -> Result<Box<dyn ClipboardBackend>, String> {
        let (jobs, incoming) = unbounded_channel();
        let shared = Arc::new(Shared {
            reports: Reports::new(on_change),
            changing: Mutex::default(),
            health: Mutex::new(Health::Good),
            usual_health: Mutex::new(Health::Good),
            images: Mutex::default(),
            shell: Mutex::default(),
            missed_write: Mutex::default(),
            jobs: jobs.downgrade(),
        });
        let of_backend = shared.clone();
        let (opened, result) = std::sync::mpsc::channel();
        let run = move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let runtime = match runtime {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = opened.send(Err(error.to_string()));
                    return;
                }
            };
            runtime.block_on(async {
                match connect(shared.clone(), images).await {
                    Ok((connection, extension, fits)) => {
                        let _ = opened.send(Ok(fits));
                        tokio::select! {
                            () = write_contents(extension, incoming, &shared, PATIENCE) => {}
                            () = follow_shell(&connection, &shared) => {
                                *lock(&shared.health) =
                                    Health::Degraded("lost the session bus".to_owned());
                            }
                        }
                    }
                    Err(problem) => {
                        let _ = opened.send(Err(problem));
                    }
                }
            });
        };
        thread::Builder::new()
            .name("clipboard-gnome".to_owned())
            .spawn(run)
            .map_err(|error| format!("gnome: {error}"))?;
        let extension = result
            .recv()
            .unwrap_or_else(|_| Err("the D-Bus thread crashed".to_owned()))
            .map_err(|problem| format!("gnome: {problem}"))?;
        Ok(Box::new(Gnome {
            jobs,
            shared: of_backend,
            extension,
        }))
    }

    async fn connect(
        shared: Arc<Shared>,
        images: bool,
    ) -> Result<(zbus::Connection, ExtensionProxy<'static>, Extension), String> {
        let connect = async {
            let connection = zbus::connection::Builder::session()
                .serve_at(SERVICE_PATH, Service(shared.clone()))
                .build()
                .await?;
            let extension = ExtensionProxy::new(&connection).await?;
            zbus::Result::Ok((connection, extension))
        };
        let (connection, extension) = connect
            .await
            .map_err(|error| format!("cannot use the session bus: {error}"))?;
        let description = wait_for_extension(&extension).await?;
        let fits = shared.meet(extension_version(&description), images);
        *lock(&shared.shell) = shell_address(&connection).await;
        // Only now, so that the extension does not call us before we know it.
        connection
            .request_name_with_flags(SERVICE_NAME, RequestNameFlags::DO_NOT_QUEUE)
            .await
            .map_err(|error| format!("cannot get the name {SERVICE_NAME}: {error}"))?;
        Ok((connection, extension, fits))
    }

    async fn wait_for_extension(extension: &ExtensionProxy<'_>) -> Result<String, String> {
        let give_up = Instant::now() + PATIENCE;
        loop {
            if let Some(description) = describe(extension).await {
                return Ok(description);
            }
            if Instant::now() >= give_up {
                return Err("the GNOME Shell extension is not running".to_owned());
            }
            sleep(Duration::from_millis(500)).await;
        }
    }

    async fn shell_address(connection: &zbus::Connection) -> Option<String> {
        let bus = DBusProxy::new(connection).await.ok()?;
        let owner = bus.get_name_owner(SHELL_NAME.try_into().ok()?).await.ok()?;
        Some(owner.to_string())
    }

    /// Keeps the address of the shell up to date. Ends with the connection.
    async fn follow_shell(connection: &zbus::Connection, shared: &Shared) {
        let Ok(bus) = DBusProxy::new(connection).await else {
            return;
        };
        let changes = bus.receive_name_owner_changed_with_args(&[(0, SHELL_NAME)]);
        let Ok(mut changes) = changes.await else {
            return;
        };
        // It may have changed before we were listening.
        *lock(&shared.shell) = shell_address(connection).await;
        while let Some(change) = changes.next().await {
            if let Ok(change) = change.args() {
                *lock(&shared.shell) = change.new_owner().as_ref().map(|name| name.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        os::unix::net::UnixStream,
        sync::mpsc::{Receiver, channel},
    };

    use tokio::sync::mpsc::unbounded_channel;
    use zbus::{Connection, Message, connection::Builder};

    use super::*;

    const PATH: &str = "/org/rclinc/Daemon1";
    const INTERFACE: &str = "org.rclinc.Daemon1";
    const SHELL: &str = ":1.7";

    fn shared(jobs: WeakUnboundedSender<Job>) -> (Arc<Shared>, Receiver<ClipboardChange>) {
        let (sender, changes) = channel();
        let shared = Shared {
            reports: Reports::new(Arc::new(move |change| {
                let _ = sender.send(change);
            })),
            changing: Mutex::default(),
            health: Mutex::new(Health::Good),
            usual_health: Mutex::new(Health::Good),
            images: Mutex::new(true),
            shell: Mutex::new(Some(SHELL.to_owned())),
            missed_write: Mutex::default(),
            jobs,
        };
        (Arc::new(shared), changes)
    }

    /// Two connected ends without a bus. The first one serves `interface`.
    async fn connected<I: zbus::object_server::Interface>(
        path: &'static str,
        interface: I,
    ) -> (Connection, Connection) {
        let (server, client) = UnixStream::pair().unwrap();
        let server = Builder::unix_stream(server)
            .server(zbus::Guid::generate())
            .p2p()
            .serve_at(path, interface)
            .build();
        let client = Builder::unix_stream(client).p2p().build();
        let (server, client) = tokio::join!(server, client);
        (server.unwrap(), client.unwrap())
    }

    /// Calls the service with a sender of our choice, which only works because
    /// there is no bus. Returns the name of the error, if any.
    async fn call<B: serde::Serialize + zbus::DynamicType>(
        connection: &Connection,
        sender: Option<&str>,
        method: &str,
        body: &B,
    ) -> Option<String> {
        let mut builder = Message::method_call(PATH, method).interface(INTERFACE);
        if let Some(sender) = sender {
            builder = builder.sender(sender);
        }
        let message = builder.build(body).unwrap();
        let serial = message.primary_header().serial_num();
        let mut replies = zbus::MessageStream::from(connection);
        connection.send(&message).await.unwrap();
        loop {
            let reply = next(&mut replies).await;
            let header = reply.header();
            if header.reply_serial() == Some(serial) {
                return header.error_name().map(|name| name.to_string());
            }
        }
    }

    async fn next(messages: &mut zbus::MessageStream) -> Message {
        use tokio_stream::StreamExt;
        let message = timeout(Duration::from_secs(10), messages.next());
        message.await.unwrap().unwrap().unwrap()
    }

    #[test]
    fn invariant_s10_only_the_shell_passes_the_caller_check() {
        assert!(is_from_shell(Some(":1.7"), Some(":1.7")));
        assert!(!is_from_shell(Some(":1.8"), Some(":1.7")));
        assert!(!is_from_shell(Some(":1.70"), Some(":1.7")));
        assert!(!is_from_shell(None, Some(":1.7")));
        assert!(!is_from_shell(Some(":1.7"), None));
        assert!(!is_from_shell(None, None));
    }

    #[tokio::test]
    async fn invariant_s10_calls_from_others_are_refused() {
        let (writes, mut written) = unbounded_channel();
        let (shared, changes) = shared(writes.downgrade());
        *lock(&shared.missed_write) = Some(Content::Text(ClipText::new("missed")));
        let (_server, client) = connected(PATH, Service(shared)).await;
        for sender in [None, Some(":1.8")] {
            let error = call(&client, sender, "ClipboardChanged", &("text", false)).await;
            assert_eq!(
                error.as_deref(),
                Some("org.freedesktop.DBus.Error.AccessDenied")
            );
            let error = call(&client, sender, "ImageChanged", &(vec![1_u8],)).await;
            assert!(error.unwrap().ends_with("AccessDenied"));
            for method in ["ClipboardChanging", "ImageTooLarge", "ExtensionReady"] {
                assert!(call(&client, sender, method, &()).await.is_some());
            }
        }
        assert!(changes.try_recv().is_err());
        assert!(written.try_recv().is_err());
    }

    #[tokio::test]
    async fn invariant_s10_the_service_has_no_method_to_read_the_clipboard() {
        let (writes, _) = unbounded_channel();
        let (shared, _changes) = shared(writes.downgrade());
        let (_server, client) = connected(PATH, Service(shared)).await;
        let proxy = zbus::fdo::IntrospectableProxy::builder(&client)
            .destination(INTERFACE)
            .path(PATH)
            .build()
            .await
            .unwrap();
        let description = proxy.introspect().await.unwrap();
        let ours = description.split(&format!("\"{INTERFACE}\"")).nth(1);
        let ours = ours.unwrap().split("</interface>").next().unwrap();
        let methods: Vec<_> = ours
            .split("<method name=\"")
            .skip(1)
            .map(|method| method.split('"').next().unwrap())
            .collect();
        let expected = [
            "ClipboardChanging",
            "ClipboardChanged",
            "ImageChanged",
            "ImageTooLarge",
            "ExtensionReady",
        ];
        assert_eq!(methods, expected);
        for forbidden in ["direction=\"out\"", "<signal", "<property"] {
            assert!(!ours.contains(forbidden), "{ours}");
        }
    }

    /// The extension declares its interface in JavaScript.
    #[test]
    fn invariant_s10_the_extension_offers_nothing_but_writing() {
        let source = include_str!("../../../gnome-extension/extension.js");
        let methods: Vec<_> = source.split("<method name=\"").skip(1).collect();
        // The last one only turns the reports about images on and off.
        assert_eq!(methods.len(), 3);
        for (method, name) in methods
            .iter()
            .zip(["WriteText", "WriteImage", "ReportImages"])
        {
            assert!(method.starts_with(&format!("{name}\"")));
        }
        for forbidden in ["direction=\"out\"", "<signal", "<property"] {
            assert!(!source.contains(forbidden), "{forbidden}");
        }
        // Both sides have to agree on the names.
        for name in ["org.gnome.Shell.Extensions.Rclinc", INTERFACE, PATH] {
            assert!(source.contains(name), "{name}");
        }
    }

    #[test]
    fn the_extension_tells_its_version_in_its_description() {
        let source = include_str!("../../../gnome-extension/extension.js");
        assert_eq!(extension_version(source), Some(EXTENSION_VERSION));
        assert_eq!(compare(extension_version(source)), Extension::Fits);
        let newer = "<node><annotation value=\"x\" name=\"y\"/>\
                     <annotation name=\"org.rclinc.Version\" value=\"9\"/></node>";
        assert_eq!(compare(extension_version(newer)), Extension::Newer);
        for older in [
            "",
            "<interface name=\"org.rclinc.Version\" value=\"9\"/>",
            "<annotation name=\"org.rclinc.Version\" value=\"x\"/>",
        ] {
            assert_eq!(compare(extension_version(older)), Extension::Older);
        }
    }

    #[tokio::test]
    async fn changes_arrive_in_order_with_their_sensitivity() {
        let (writes, _) = unbounded_channel();
        let (shared, changes) = shared(writes.downgrade());
        let (_server, client) = connected(PATH, Service(shared)).await;
        for number in 0..20 {
            let body = (format!("text {number}"), number % 2 == 1);
            let error = call(&client, Some(SHELL), "ClipboardChanged", &body).await;
            assert_eq!(error, None);
        }
        for number in 0..20 {
            let change = changes.try_recv().unwrap();
            assert_eq!(change.text.as_str(), format!("text {number}"));
            let expected = [Sensitivity::NotSensitive, Sensitivity::Sensitive];
            assert_eq!(change.sensitivity, expected[number % 2]);
        }
    }

    #[tokio::test]
    async fn invariant_s7_calls_with_unexpected_arguments_are_errors() {
        let (writes, _) = unbounded_channel();
        let (shared, changes) = shared(writes.downgrade());
        let (_server, client) = connected(PATH, Service(shared)).await;
        let shell = Some(SHELL);
        assert!(
            call(&client, shell, "ClipboardChanged", &())
                .await
                .is_some()
        );
        let body = (7_u32, "x");
        assert!(
            call(&client, shell, "ClipboardChanged", &body)
                .await
                .is_some()
        );
        assert!(call(&client, shell, "ReadClipboard", &()).await.is_some());
        assert!(changes.try_recv().is_err());
        let body = ("still works", false);
        assert_eq!(call(&client, shell, "ClipboardChanged", &body).await, None);
    }

    /// Stands in for the extension.
    struct FakeExtension {
        written: tokio::sync::mpsc::UnboundedSender<Written>,
        answers: Arc<Mutex<bool>>,
    }

    /// The calls it has got.
    #[derive(Debug, PartialEq, Eq)]
    enum Written {
        Text(String),
        Image(Vec<u8>),
        ReportImages(bool),
    }

    impl FakeExtension {
        async fn take(&self, call: Written) {
            if !*lock(&self.answers) {
                std::future::pending::<()>().await;
            }
            let _ = self.written.send(call);
        }
    }

    #[zbus::interface(name = "org.gnome.Shell.Extensions.Rclinc")]
    impl FakeExtension {
        async fn write_text(&self, text: String) {
            self.take(Written::Text(text)).await;
        }

        async fn write_image(&self, png: Vec<u8>) {
            self.take(Written::Image(png)).await;
        }

        async fn report_images(&self, wanted: bool) {
            self.take(Written::ReportImages(wanted)).await;
        }
    }

    /// Only to compare jobs of other kinds.
    impl PartialEq for super::Written {
        fn eq(&self, _: &Self) -> bool {
            false
        }
    }
    impl Eq for super::Written {}

    #[tokio::test]
    async fn invariant_s28_an_image_is_there_once_the_extension_says_so() {
        let (written, mut arrived) = unbounded_channel();
        let extension = FakeExtension {
            written,
            answers: Arc::new(Mutex::new(true)),
        };
        let path = "/org/gnome/Shell/Extensions/Rclinc";
        let (_server, client) = connected(path, extension).await;
        let proxy = ExtensionProxy::new(&client).await.unwrap();
        let (jobs, incoming) = unbounded_channel();
        let (shared, changes) = shared(jobs.downgrade());
        let (_service, shell) = connected(PATH, Service(shared.clone())).await;
        // Another program had copied something, which has not arrived yet.
        call(&shell, Some(SHELL), "ClipboardChanging", &()).await;
        let (sender, told) = channel();
        for number in [1, 2] {
            let sender = sender.clone();
            let tell = move || sender.send(number).unwrap();
            let job = Job::WriteImage(image(), super::Written(Box::new(tell)));
            jobs.send(job).unwrap();
        }
        drop(jobs);
        write_contents(proxy, incoming, &shared, Duration::from_secs(10)).await;
        assert!(matches!(arrived.recv().await, Some(Written::Image(_))));
        // The second one has replaced the first one before that got anywhere.
        assert_eq!(told.try_iter().collect::<Vec<_>>(), [2]);
        let body = ("from before", false);
        call(&shell, Some(SHELL), "ClipboardChanged", &body).await;
        assert!(changes.try_recv().is_err());
    }

    fn text(text: &str) -> Content {
        Content::Text(ClipText::new(text))
    }

    fn image() -> Image {
        let png = rclinc_image::encode(3, 2, false, |_, _| Ok(())).unwrap();
        Image::png(3, 2, png)
    }

    #[tokio::test]
    async fn a_silent_extension_degrades_the_backend_until_it_is_back() {
        let (written, mut arrived) = unbounded_channel();
        let answers = Arc::new(Mutex::new(false));
        let extension = FakeExtension {
            written,
            answers: answers.clone(),
        };
        let path = "/org/gnome/Shell/Extensions/Rclinc";
        let (_server, client) = connected(path, extension).await;
        let proxy = ExtensionProxy::new(&client).await.unwrap();

        let (writes, incoming) = unbounded_channel();
        let (shared, _changes) = shared(writes.downgrade());
        let writer = shared.clone();
        let task = tokio::spawn(async move {
            write_contents(proxy, incoming, &writer, Duration::from_millis(200)).await;
        });
        writes.send(Job::Write(text("hello"))).unwrap();
        let degraded = async {
            while *lock(&shared.health) == Health::Good {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        timeout(Duration::from_secs(10), degraded).await.unwrap();

        // Once the extension reports back it gets the text it missed.
        *lock(&answers) = true;
        let (_service, shell) = connected(PATH, Service(shared.clone())).await;
        assert_eq!(call(&shell, Some(SHELL), "ExtensionReady", &()).await, None);
        let mut next = async || {
            let call = timeout(Duration::from_secs(10), arrived.recv());
            call.await.unwrap().unwrap()
        };
        assert_eq!(next().await, Written::ReportImages(true));
        assert_eq!(next().await, Written::Text("hello".to_owned()));

        // An image goes the same way, and comes back if it was missed.
        let image = image();
        *lock(&shared.missed_write) = Some(Content::Image(image.clone()));
        call(&shell, Some(SHELL), "ExtensionReady", &()).await;
        assert_eq!(next().await, Written::ReportImages(true));
        let bytes = image.data().as_bytes().to_vec();
        assert_eq!(next().await, Written::Image(bytes));

        // Dropping the backend ends the writer.
        drop(writes);
        timeout(Duration::from_secs(10), task)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(*lock(&shared.health), Health::Good);
        assert!(lock(&shared.missed_write).is_none());
    }

    #[tokio::test]
    async fn invariant_s17_a_text_read_before_the_end_of_a_pause_is_dropped() {
        let (writes, mut written) = unbounded_channel();
        let (shared, changes) = shared(writes.downgrade());
        let (_server, client) = connected(PATH, Service(shared.clone())).await;
        let shell = Some(SHELL);
        *lock(&shared.missed_write) = Some(text("from before the pause"));
        call(&client, shell, "ClipboardChanging", &()).await;
        shared.settle();
        let body = ("private", false);
        assert_eq!(call(&client, shell, "ClipboardChanged", &body).await, None);
        assert!(changes.try_recv().is_err());
        call(&client, shell, "ExtensionReady", &()).await;
        assert_eq!(written.try_recv().unwrap(), Job::Greet);
        assert!(written.try_recv().is_err());

        call(&client, shell, "ClipboardChanging", &()).await;
        let body = ("afterwards", false);
        call(&client, shell, "ClipboardChanged", &body).await;
        assert_eq!(changes.try_recv().unwrap().text.as_str(), "afterwards");
    }

    #[tokio::test]
    async fn a_newer_copy_replaces_a_missed_write() {
        let (writes, mut written) = unbounded_channel();
        let (shared, _changes) = shared(writes.downgrade());
        *lock(&shared.missed_write) = Some(text("old"));
        let (_server, client) = connected(PATH, Service(shared)).await;
        let body = ("new", false);
        call(&client, Some(SHELL), "ClipboardChanged", &body).await;
        call(&client, Some(SHELL), "ExtensionReady", &()).await;
        assert_eq!(written.try_recv().unwrap(), Job::Greet);
        assert!(written.try_recv().is_err());
    }

    #[tokio::test]
    async fn images_are_checked_before_they_are_reported() {
        let (writes, _) = unbounded_channel();
        let (shared, changes) = shared(writes.downgrade());
        let (_server, client) = connected(PATH, Service(shared.clone())).await;
        let shell = Some(SHELL);
        let copy = async |png: &[u8]| {
            call(&client, shell, "ClipboardChanging", &()).await;
            let body = (png.to_vec(),);
            assert_eq!(call(&client, shell, "ImageChanged", &body).await, None);
        };
        let next = || changes.recv_timeout(Duration::from_secs(10)).unwrap();

        let image = image();
        copy(image.data().as_bytes()).await;
        let change = next();
        assert_eq!(change.sensitivity, Sensitivity::NotSensitive);
        assert!(
            matches!(change.image, Some(CopiedImage::Read { image: read, .. }) if read == image)
        );

        // Not an image at all. The next one does not wait for it.
        copy(b"RCLINC_TEST_MARKER").await;
        assert_eq!(call(&client, shell, "ImageTooLarge", &()).await, None);
        assert_eq!(next().image, Some(CopiedImage::TooLarge));

        // Read before a pause ended, or while images are turned off.
        call(&client, shell, "ClipboardChanging", &()).await;
        shared.settle();
        call(&client, shell, "ImageTooLarge", &()).await;
        *lock(&shared.images) = false;
        copy(image.data().as_bytes()).await;
        call(&client, shell, "ImageTooLarge", &()).await;
        call(&client, shell, "ClipboardChanged", &("text", false)).await;
        assert_eq!(next().text.as_str(), "text");
    }

    #[tokio::test]
    async fn an_older_extension_still_takes_texts() {
        let (written, mut arrived) = unbounded_channel();
        let extension = FakeExtension {
            written,
            answers: Arc::new(Mutex::new(true)),
        };
        let path = "/org/gnome/Shell/Extensions/Rclinc";
        let (_server, client) = connected(path, extension).await;
        let proxy = ExtensionProxy::new(&client).await.unwrap();
        let (jobs, incoming) = unbounded_channel();
        let (shared, _changes) = shared(jobs.downgrade());

        assert_eq!(shared.meet(Some(1), false), Extension::Older);
        assert_eq!(*lock(&shared.health), Health::Good, "nobody wants images");
        assert_eq!(shared.meet(Some(1), true), Extension::Older);
        assert!(!*lock(&shared.images));
        jobs.send(Job::Greet).unwrap();
        jobs.send(Job::Write(text("still works"))).unwrap();
        drop(jobs);
        write_contents(proxy, incoming, &shared, Duration::from_secs(10)).await;
        // It has not been asked for images, which would be an error.
        assert_eq!(
            arrived.recv().await,
            Some(Written::Text("still works".to_owned()))
        );
        assert!(arrived.try_recv().is_err());
        let needs_update = Health::Degraded(NEEDS_UPDATE.to_owned());
        assert_eq!(*lock(&shared.health), needs_update);
        for version in [2, 9] {
            shared.meet(Some(version), true);
            assert!(*lock(&shared.images), "{version}");
        }
    }
}
