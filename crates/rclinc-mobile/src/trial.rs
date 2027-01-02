//! Uses the app like a person would, and checks what the page says. Only in debug builds.

use std::{future::Future, sync::Arc, time::Duration};

use anyhow::{Context, bail};
use rclinc_client::Client;
use rclinc_shell::{Inputs, Report, Screen, compare};
use rclinc_ui_model::{Action, Fields, Input, Step, View};
use tokio::{sync::watch, time::timeout};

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
            Err(_) => bail!("the page never showed {name}"),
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
}

impl Hands {
    fn press(&self, action: Action) {
        self.inputs.send(Input::Act(action, Fields::new()));
    }
}

/// Carries out the trial with this name. Returns what it has seen.
pub async fn run(name: &str, hands: Hands) -> anyhow::Result<String> {
    match name {
        "welcome" => welcome(hands).await,
        name => bail!("there is no self-test called {name:?}"),
    }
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

/// Whether it is this page.
fn is_step(name: &str) -> impl Fn(&View) -> bool {
    move |view| view.page.contains(name)
}

/// Asks again and again until there is something, for half a minute.
pub async fn eventually<T>(what: &str, get: impl AsyncFn() -> Option<T>) -> anyhow::Result<T> {
    let poll = async {
        let mut ticks = tokio::time::interval(Duration::from_millis(100));
        loop {
            if let Some(it) = get().await {
                return it;
            }
            ticks.tick().await;
        }
    };
    within(what, poll).await
}

async fn within<T>(what: &str, work: impl Future<Output = T>) -> anyhow::Result<T> {
    let result = timeout(Duration::from_secs(30), work).await;
    result.with_context(|| format!("there was never {what}"))
}
