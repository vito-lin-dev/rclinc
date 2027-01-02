//! The running daemon: a node that other programs of the same user can ask through the control
//! channel.

use std::sync::Arc;

use anyhow::Context;
use rclinc_clipboard::{notify::Notifier, platform::ControlListener};
use rclinc_core::{Direction, v2::DeviceKind};
use rclinc_net::{EndpointAddr, NetConfig};
use rclinc_node::{ClipboardFactory, DataDir, Node, NodeSetup};
use tokio::{sync::oneshot, task::JoinHandle};

use crate::control;

/// What a daemon needs to start.
pub struct DaemonSetup {
    /// Key, state and settings.
    pub data_dir: DataDir,
    /// The clipboard to synchronise.
    pub clipboard: ClipboardFactory,
    /// How to reach other devices.
    pub network: NetConfig,
    /// Which way texts travel.
    pub direction: Direction,
    /// Whether to synchronise images, if the clipboard can.
    pub images: bool,
    /// Tells the user about changes to the group.
    pub notifier: Box<dyn Notifier>,
}

/// Handle to a running daemon. Dropping it without [`Daemon::stop`] stops the
/// daemon as well, but does not wait for it.
#[derive(Debug)]
pub struct Daemon {
    stop: oneshot::Sender<()>,
    task: JoinHandle<anyhow::Result<()>>,
    address: EndpointAddr,
}

impl Daemon {
    /// Starts a daemon. Works without any network connection.
    pub async fn start(setup: DaemonSetup) -> anyhow::Result<Self> {
        let DaemonSetup {
            data_dir,
            clipboard,
            network,
            direction,
            images,
            notifier,
        } = setup;
        // Held for as long as there is a socket. Giving up the lock any earlier would let us
        // remove the socket of the next daemon.
        let data_dir = Arc::new(data_dir);
        let listener = ControlListener::bind(data_dir.path())
            .await
            .context("cannot open the control channel")?;
        let node = Node::start(NodeSetup {
            kind: DeviceKind::Desktop,
            data_dir: data_dir.clone(),
            clipboard,
            network,
            direction,
            images,
            notifier,
        })
        .await?;
        let address = node.address();
        let server = tokio::spawn(control::serve(listener, node.requests()));
        let (stop, stopped) = oneshot::channel::<()>();
        let task = tokio::spawn(async move {
            let stopped = async {
                // Also if nobody is left who could say so.
                let _ = stopped.await;
            };
            let result = node.run_until(stopped).await;
            server.abort();
            let _ = server.await;
            drop(data_dir);
            result
        });
        Ok(Self {
            stop,
            task,
            address,
        })
    }

    /// Addresses under which daemons on this machine can reach this one.
    pub fn address(&self) -> EndpointAddr {
        self.address.clone()
    }

    /// Says goodbye to the other members and stops.
    pub async fn stop(self) -> anyhow::Result<()> {
        let _ = self.stop.send(());
        self.task.await.context("the daemon crashed")?
    }

    /// Waits until the daemon fails or `shutdown` completes, then stops it.
    pub async fn run_until(
        mut self,
        shutdown: impl Future<Output = std::io::Result<()>>,
    ) -> anyhow::Result<()> {
        tokio::select! {
            result = &mut self.task => result.context("the daemon crashed")?,
            result = shutdown => {
                result.context("cannot listen for signals")?;
                self.stop().await
            }
        }
    }
}
