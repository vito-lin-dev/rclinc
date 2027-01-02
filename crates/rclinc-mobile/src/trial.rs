//! Uses the app like a person would, and checks what the page says. Only in debug builds.

use std::{future::Future, sync::Arc, time::Duration};

use anyhow::{Context, bail};
use rclinc_client::{Client, ImageState};
use rclinc_core::{ClipText, Command, DeviceName, PeerAddr};
use rclinc_shell::{Inputs, Report, Screen, SelfTest, compare};
use rclinc_ui_model::{
    Action, Clip, Fields, Input, Language, Permit, Platform, Squares, Step, Tab, View,
    samples::{self, Samples},
};
use tokio::{sync::watch, time::timeout};

use crate::{
    System,
    scanner::{self, Picture},
    send::Content,
};

/// What was on the page the last time it told: the view, or what was wrong with it.
type Page = Option<Result<View, String>>;

/// Follows what can be read on the page.
#[derive(Debug, Default)]
pub struct Trial(watch::Sender<Page>);

impl Trial {
    /// The page has told what it shows.
    pub fn reported(&self, report: &Report, screen: &Screen) {
        let (revision, view) = screen.present();
        if report.revision == revision {
            let result = compare(&view, report).map(|()| view);
            self.0.send_replace(Some(result));
        }
    }

    /// What the page shows, if that is right.
    fn latest(&self) -> Option<View> {
        self.0.borrow().clone()?.ok()
    }

    /// Waits until the page shows something like that.
    pub async fn page(&self, name: &str, fits: impl Fn(&View) -> bool) -> anyhow::Result<View> {
        let mut pages = self.0.subscribe();
        let fitting = pages.wait_for(|page| match page {
            None => false,
            Some(Ok(view)) => fits(view),
            Some(Err(_)) => true,
        });
        let page = match timeout(Duration::from_secs(60), fitting).await {
            Ok(page) => page?.clone(),
            Err(_) => {
                let page = self.latest().map_or_else(String::new, |view| view.page);
                bail!("the page never showed {name}, but {page:?}")
            }
        };
        let view = page.context("nothing was shown")?;
        view.map_err(anyhow::Error::msg)
    }
}

/// What a trial works with.
#[derive(Clone)]
pub struct Hands {
    /// Reads what is on the page.
    pub trial: Arc<Trial>,
    /// Presses buttons.
    pub inputs: Inputs,
    /// Asks the node.
    pub client: Client,
    /// Looks at the clipboard.
    pub system: Arc<dyn System>,
}

impl Hands {
    fn press(&self, action: Action) {
        self.inputs.send(Input::Act(action, Fields::new()));
    }
}

/// Carries out the trial with this name, which may have something behind it. Returns what it has
/// seen.
pub async fn run(name: &str, hands: Hands) -> anyhow::Result<String> {
    let (name, with) = name.split_once(' ').unwrap_or((name, ""));
    match name {
        "welcome" => welcome(hands).await,
        "pair" => pair(hands, with).await,
        "scan" => scan(hands, with).await,
        "camera" => camera(hands).await,
        "reconnect" => reconnect(hands).await,
        "show" => show(hands).await,
        "check" => check(hands).await,
        "receive" => receive(hands).await,
        "stay" => stay(hands, with).await,
        "returned" => returned(hands).await,
        "button" => button(hands).await,
        "download" => download(hands).await,
        "image" => image(hands).await,
        "metered" => metered(hands).await,
        "private" => private(hands).await,
        "lose_key" => lose_key(hands).await,
        "key_lost" => key_lost(hands).await,
        "local_network" => local_network(hands).await,
        name => bail!("there is no self-test called {name:?}"),
    }
}

/// One screen with content that looks real and is made up, for the documents.
pub fn sample(name: &str, language: Language, screen: &Screen) -> anyhow::Result<SelfTest> {
    let texts: &[&str] = match language {
        Language::English => &[
            "Meet at the station at 6 pm",
            "https://www.example.com/recipes/soup",
            "Milk, bread, apples",
        ],
        Language::Chinese => &[
            "晚上六點在車站見",
            "https://www.example.com/recipes/soup",
            "牛奶、麵包、蘋果",
        ],
    };
    let samples = Samples {
        language,
        platform: Platform::Android,
        name: DeviceName::new("laptop")?,
        texts: texts.iter().map(|text| (*text).to_owned()).collect(),
        reason: "no answer".to_owned(),
    };
    let mut all = samples.all().into_iter();
    let (_, model) = all
        .find(|(other, _)| other == name)
        .context("there is no such screen")?;
    let view = model.view(samples::NOW);
    Ok(SelfTest::of(vec![(name.to_owned(), view)], screen))
}

/// A new device shows the first page, and its node runs inside the app.
async fn welcome(hands: Hands) -> anyhow::Result<String> {
    let trial = &hands.trial;
    trial.page("the first page", is_step("Welcome")).await?;
    // From here on, the app may create a key.
    hands.press(Action::Setup(Step::Name));
    trial.page("the next page", is_step("Name")).await?;
    let id = eventually("an answer of the node", async || {
        hands.client.id().await.ok()
    });
    id.await?;
    Ok("the first pages are there and the node runs".to_owned())
}

/// Joins the device `with` a code and an address, and shares a text with it in both directions.
async fn pair(hands: Hands, with: &str) -> anyhow::Result<String> {
    let (code, peer) = with.split_once(' ').context("no address")?;
    let peer: PeerAddr = peer.parse()?;
    hands
        .trial
        .page("the first page", is_step("Welcome"))
        .await?;
    hands.press(Action::Setup(Step::Name));
    let id = eventually("an answer of the node", async || {
        hands.client.id().await.ok()
    });
    id.await?;
    let join = hands.client.pair_join(code.parse()?, Some(peer), None);
    join.await?;
    online(&hands, 1).await?;
    let text = ClipText::new(format!("{MARKER}from the phone"));
    hands.client.execute(Command::Push(text)).await?;
    has(&hands, "from the computer").await?;
    Ok("paired, and both texts have arrived".to_owned())
}

/// Joins `with` what a QR code says. The camera is the only part that is not real. Saying no
/// first leaves the code of the other device valid, because that one hears nothing about it.
async fn scan(hands: Hands, with: &str) -> anyhow::Result<String> {
    let trial = &hands.trial;
    let squares = Squares::of(with).context("too long for a QR code")?;
    let (picture, width) = picture(&squares);
    let scanned = scanner::read(Picture {
        luma: &picture,
        width,
        height: width,
        stride: width,
    });
    let scanned = scanned.context("the code cannot be read")?;
    to_joining(&hands).await?;
    for answer in [Action::Dismiss, Action::Accept] {
        hands.inputs.send(Input::Scanned(scanned.clone()));
        trial.page("the question", is_step("Accepting")).await?;
        let is_no = answer == Action::Dismiss;
        hands.press(answer);
        if is_no {
            trial.page("the page before", is_step("SetupJoin")).await?;
            // The node may still be on its way.
            let status = eventually("a status", async || hands.client.status().await.ok());
            let status = status.await?;
            anyhow::ensure!(status.members == 0, "the phone has joined somebody");
        }
    }
    trial
        .page("the end of the setup", is_step("SetupDone"))
        .await?;
    online(&hands, 1).await?;
    Ok("nothing happened after no, and the phone has joined after yes".to_owned())
}

/// What a camera sees in front of a screen, and how wide that is.
fn picture(squares: &Squares) -> (Vec<u8>, usize) {
    const DOTS: usize = 6;
    let side = (squares.size + 8) * DOTS;
    let dark = squares.dark.as_bytes();
    let at = |dot: usize| (dot / DOTS).checked_sub(4).filter(|it| *it < squares.size);
    let all = (0..side).flat_map(|y| (0..side).map(move |x| (at(x), at(y))));
    let is_dark = |(x, y): (Option<usize>, Option<usize>)| {
        let place = x.zip(y).map(|(x, y)| y * squares.size + x);
        place.and_then(|place| dark.get(place)) == Some(&b'1')
    };
    let dots = all.map(|dot| if is_dark(dot) { 30 } else { 220 });
    (dots.collect(), side)
}

/// The system asks about the camera, and the window for it opens. Whoever runs this allows it and
/// goes back.
async fn camera(hands: Hands) -> anyhow::Result<String> {
    to_joining(&hands).await?;
    hands.press(Action::Scan);
    at("scanning");
    Ok("the camera was asked for".to_owned())
}

/// Goes through the first setup until the user can join other devices.
async fn to_joining(hands: &Hands) -> anyhow::Result<()> {
    let trial = &hands.trial;
    trial.page("the first page", is_step("Welcome")).await?;
    hands.press(Action::Setup(Step::Name));
    trial.page("the name", is_step("Name")).await?;
    hands.press(Action::Setup(Step::Join));
    trial.page("the page to join", is_step("SetupJoin")).await?;
    Ok(())
}

/// Loses the connection and gets it back, without anybody doing something here. What was copied
/// in between arrives as well.
async fn reconnect(hands: Hands) -> anyhow::Result<String> {
    online(&hands, 1).await?;
    at("connected");
    online(&hands, 0).await?;
    at("offline");
    let lost = std::time::Instant::now();
    has(&hands, "while the phone was offline").await?;
    Ok(format!(
        "it was connected again after {} s",
        lost.elapsed().as_secs()
    ))
}

/// Takes what comes from the computer while the app is in front.
async fn receive(hands: Hands) -> anyhow::Result<String> {
    online(&hands, 1).await?;
    at("in front");
    pasted(&hands, "while in front").await?;
    Ok("the clipboard has it".to_owned())
}

/// Stays connected while another app is in front. Whoever runs this leaves the app and comes back
/// `with` the clipboard as it is, or ignoring what comes from the background.
async fn stay(hands: Hands, with: &str) -> anyhow::Result<String> {
    let is_ignored = with == "ignored";
    // What the computer sends has to differ, because the phone still has that of the last time.
    let text = match is_ignored {
        true => "ignored at first",
        false => "in the background",
    };
    online(&hands, 1).await?;
    hands.press(Action::SetKeep(true));
    kept(&hands, true).await?;
    at("kept");
    hidden(&hands).await?;
    at("behind");
    has(&hands, text).await?;
    at("arrived");
    seen(&hands).await?;
    pasted(&hands, text).await?;
    hands.press(Action::Go(Tab::Check));
    // Either the phone writes from there, or the app has noticed that it does not. That takes a
    // moment after it has come back.
    let findings = match is_ignored {
        true => &["ignored in the background"][..],
        false => &[
            "works; in the background as well",
            "ignored in the background",
        ],
    };
    let found = eventually("the finding", async || {
        hands.press(Action::Check);
        let view = hands.trial.latest()?;
        findings.iter().find(|text| contains(text)(&view))
    });
    let found = found.await?;
    at("back");
    if is_ignored {
        hidden(&hands).await?;
        at("behind again");
        has(&hands, "with a notification").await?;
        at("offered");
        seen(&hands).await?;
        pasted(&hands, "with a notification").await?;
    }
    hands.press(Action::SetKeep(false));
    kept(&hands, false).await?;
    Ok(format!("{found}; it has ended afterwards"))
}

/// The system has ended the process, and the user opens the app again.
async fn returned(hands: Hands) -> anyhow::Result<String> {
    pasted(&hands, "while the app was gone").await?;
    Ok("the last text is here and in the clipboard".to_owned())
}

/// The button on the first page sends the clipboard. Whoever runs this has copied something.
async fn button(hands: Hands) -> anyhow::Result<String> {
    const BUTTON: &str = "\"SendClipboard\"";
    online(&hands, 1).await?;
    hands.trial.page("the button", contains(BUTTON)).await?;
    at("offered");
    hands.press(Action::SendClipboard);
    let sent = contains("Sent to 1 device.");
    hands.trial.page("the result", sent).await?;
    let gone = |view: &View| !contains(BUTTON)(view);
    hands.trial.page("no button any more", gone).await?;
    Ok("it was sent, and the button has gone".to_owned())
}

/// The page about a newer version opens in the browser.
async fn download(hands: Hands) -> anyhow::Result<String> {
    hands.trial.page("anything", |_| true).await?;
    hands.press(Action::Download);
    Ok("asked for the page".to_owned())
}

/// An image comes from the computer while the app is in front.
async fn image(hands: Hands) -> anyhow::Result<String> {
    online(&hands, 1).await?;
    // The newest one may come again right after connecting.
    let before = newest_image(&hands).await;
    at("in front");
    let arrival = eventually_within(LONG, "an image in the clipboard", async || {
        let now = newest_image(&hands).await?;
        let is_new = before.as_ref().is_none_or(|(hash, _)| *hash != now.0);
        let is_there = hands.system.glance().clip == Some(Clip::Image);
        (is_new && now.1 == ImageState::Here && is_there).then_some(())
    });
    arrival.await?;
    Ok("the clipboard has it".to_owned())
}

/// An image comes while the traffic costs money. It is only fetched when the user wants it.
async fn metered(hands: Hands) -> anyhow::Result<String> {
    online(&hands, 1).await?;
    eventually("a network that costs money", async || {
        let network = hands.system.facts().network;
        network.is_some_and(|it| it.metered).then_some(())
    })
    .await?;
    let before = newest_image(&hands).await.map(|(hash, _)| hash);
    at("metered");
    let arrival = eventually_within(LONG, "an image that is elsewhere", async || {
        let (hash, state) = newest_image(&hands).await?;
        let is_waiting = state == ImageState::Available && before.as_ref() != Some(&hash);
        is_waiting.then_some(hash)
    });
    let hash = arrival.await?;
    let offer = hands.trial.page("the offer", contains("Tap to get it"));
    offer.await?;
    // If the connection was just lost, the image does not come, and the user can try again.
    let arrived = async || {
        hands.press(Action::Copy(hash.clone()));
        let arrived = eventually_within(Duration::from_secs(5), "the image", async || {
            (newest_image(&hands).await? == (hash.clone(), ImageState::Here)).then_some(())
        });
        arrived.await.ok()
    };
    eventually_within(LONG, "the image", arrived).await?;
    Ok("it waited for the user, and then it came".to_owned())
}

/// The newest copy, if it is an image.
async fn newest_image(hands: &Hands) -> Option<(String, ImageState)> {
    let history = hands.client.history(false).await.ok()?;
    let newest = history.into_iter().next()?;
    Some((newest.hash, newest.image?.state))
}

/// What was copied is marked as private.
async fn private(hands: Hands) -> anyhow::Result<String> {
    online(&hands, 1).await?;
    let reason = contains("marked it as private");
    hands.trial.page("the reason", reason).await?;
    let copies = hands.client.history(true).await?;
    hands.press(Action::SendClipboard);
    // The answer to a later question comes after what the button could do.
    hands.press(Action::Check);
    hands.trial.page("the page", |_| true).await?;
    let after = hands.client.history(true).await?;
    anyhow::ensure!(copies.len() == after.len(), "something was sent");
    Ok("it is explained and not sent".to_owned())
}

/// Waits until the clipboard has a text from the computer that ends like that.
async fn pasted(hands: &Hands, end: &str) -> anyhow::Result<()> {
    let wanted = format!("{MARKER}{end}");
    let poll = eventually_within(LONG, "the text in the clipboard", async || {
        // Without a look at it before, the system would tell the user each time.
        hands.system.glance().mark?;
        let parcel = hands.system.read_clipboard().ok()?;
        (parcel.content == Content::Text(wanted.clone())).then_some(())
    });
    poll.await
}

/// Waits until the system keeps the app running, or not any more.
async fn kept(hands: &Hands, is_kept: bool) -> anyhow::Result<()> {
    eventually("a change of the service", async || {
        (hands.system.facts().background.kept == is_kept).then_some(())
    })
    .await
}

/// Waits until the user is in the app.
async fn seen(hands: &Hands) -> anyhow::Result<()> {
    eventually_within(LONG, "the app in front", async || {
        hands.system.glance().is_focused.then_some(())
    })
    .await
}

/// Waits until something else is in front of the app.
async fn covered(hands: &Hands) -> anyhow::Result<()> {
    eventually("the question of the system", async || {
        (!hands.system.glance().is_focused).then_some(())
    })
    .await
}

/// Waits until nobody sees the app any more.
async fn hidden(hands: &Hands) -> anyhow::Result<()> {
    eventually_within(LONG, "the app in the background", async || {
        (!hands.system.glance().is_visible).then_some(())
    })
    .await
}

/// Shows the recent copies until somebody ends the app.
async fn show(hands: Hands) -> anyhow::Result<String> {
    hands.trial.page("the copies", contains(MARKER)).await?;
    at("shown");
    std::future::pending().await
}

/// Lets the app look at itself.
async fn check(hands: Hands) -> anyhow::Result<String> {
    // The node may not be there yet, and then the page offers to try again.
    let found = eventually_within(LONG, "the findings", async || {
        hands.press(Action::Check);
        let findings = hands.trial.page("the findings", contains("WebView"));
        timeout(Duration::from_secs(5), findings).await.ok()
    });
    let page = serde_json::to_value(found.await??)?;
    let mut report = Vec::new();
    lines(&page, &mut report);
    let start = report.iter().position(|line| line.starts_with("rclinc "));
    for line in &report[start.unwrap_or(report.len())..] {
        // Nothing in it identifies anybody.
        println!("self-test: report: {line}");
    }
    Ok("the app has looked at itself".to_owned())
}

/// All texts in a part of a view.
fn lines(value: &serde_json::Value, found: &mut Vec<String>) {
    use serde_json::Value;
    match value {
        Value::String(text) => found.push(text.clone()),
        Value::Array(parts) => parts.iter().for_each(|part| lines(part, found)),
        Value::Object(parts) => parts.values().for_each(|part| lines(part, found)),
        _ => {}
    }
}

/// The part in Kotlin has just removed the key from the Keystore. That only matters next time,
/// unless the node has not read it yet.
async fn lose_key(hands: Hands) -> anyhow::Result<String> {
    eventually("an answer of the node", async || {
        let is_running = hands.client.id().await.is_ok();
        let view = hands.trial.latest();
        (is_running || view.is_some_and(|view| contains(LOST)(&view))).then_some(())
    })
    .await?;
    Ok("the key is gone".to_owned())
}

/// What the page says then.
const LOST: &str = "secret key of this device is lost";

/// The app explains that it cannot go on, and starts over if the user wants that.
async fn key_lost(hands: Hands) -> anyhow::Result<String> {
    let trial = &hands.trial;
    trial.page("what has happened", contains(LOST)).await?;
    hands.press(Action::AskStartOver);
    trial.page("the question", is_step("StartingOver")).await?;
    hands.press(Action::StartOver);
    let id = eventually("a new device", async || hands.client.id().await.ok());
    id.await?;
    trial.page("the first setup", is_step("Setup")).await?;
    Ok("it was explained, and there is a new key".to_owned())
}

/// Android asks whether the app may talk to others in the same network. Whoever runs this says no
/// twice.
async fn local_network(hands: Hands) -> anyhow::Result<String> {
    const OPEN: &str = "may not talk to devices in your network yet";
    const REFUSED: &str = "Open the system settings";
    let trial = &hands.trial;
    to_joining(&hands).await?;
    trial.page("the reason", contains(OPEN)).await?;
    for time in ["asked once", "asked twice"] {
        hands.press(Action::Allow(Permit::LocalNetwork));
        // The page is covered as long as Android asks.
        covered(&hands).await?;
        at(time);
        seen(&hands).await?;
        let answered = async || {
            hands
                .trial
                .latest()
                .is_some_and(|view| contains(REFUSED)(&view))
        };
        if time == "asked twice" {
            eventually("a hint at the settings", async || {
                answered().await.then_some(())
            })
            .await?;
        }
    }
    hands.press(Action::Go(Tab::Check));
    hands.press(Action::Check);
    trial
        .page("the finding", contains("may not talk to devices"))
        .await?;
    Ok("the app goes on and tells how to change that".to_owned())
}

/// In every text that a test copies, so that it can look for it anywhere.
const MARKER: &str = "RCLINC_TEST_MARKER_";

/// Tells whoever runs this that it can go on.
fn at(point: &str) {
    // Together with what the other parts of the app write, and so in the right order.
    tracing::info!("self-test: at: {point}");
}

async fn online(hands: &Hands, count: usize) -> anyhow::Result<()> {
    let what = format!("a status with {count} connected");
    let status = async || hands.client.status().await.ok();
    let poll = eventually_within(LONG, &what, async || {
        status().await.filter(|now| now.online == count).map(|_| ())
    });
    poll.await
}

/// Waits for a text that ends like that.
async fn has(hands: &Hands, end: &str) -> anyhow::Result<()> {
    let wanted = format!("{MARKER}{end}");
    let poll = eventually_within(LONG, "the text", async || {
        let copies = hands.client.history(true).await.ok()?;
        let mut texts = copies.iter().filter_map(|copy| copy.text.as_ref());
        texts.any(|text| text.as_str() == wanted).then_some(())
    });
    poll.await
}

/// Whether a text is somewhere on the page.
fn contains(text: &str) -> impl Fn(&View) -> bool {
    let text = text.to_owned();
    move |view| serde_json::to_string(view).is_ok_and(|view| view.contains(&text))
}

/// Whether it is this page.
fn is_step(name: &str) -> impl Fn(&View) -> bool {
    move |view| view.page.contains(name)
}

/// Asks again and again until there is something, for half a minute.
pub async fn eventually<T>(what: &str, get: impl AsyncFn() -> Option<T>) -> anyhow::Result<T> {
    eventually_within(Duration::from_secs(30), what, get).await
}

/// Enough for a network that comes and goes.
const LONG: Duration = Duration::from_secs(90);

async fn eventually_within<T>(
    limit: Duration,
    what: &str,
    get: impl AsyncFn() -> Option<T>,
) -> anyhow::Result<T> {
    let poll = async {
        let mut ticks = tokio::time::interval(Duration::from_millis(100));
        loop {
            if let Some(it) = get().await {
                return it;
            }
            ticks.tick().await;
        }
    };
    within(limit, what, poll).await
}

async fn within<T>(
    limit: Duration,
    what: &str,
    work: impl Future<Output = T>,
) -> anyhow::Result<T> {
    let result = timeout(limit, work).await;
    result.with_context(|| format!("there was never {what}"))
}
