//! Asking a node that runs in the same process, without the control channel.

use std::{fmt::Debug, future::Future, pin::Pin};

use crate::{ClientError, Request, Response, Topic};

/// What a [`LocalNode`] answers. After [`Response::Subscribed`], with everything that changes
/// from then on.
pub type Answer<'a> = Pin<
    Box<dyn Future<Output = Result<(Response, Option<Box<dyn Topics>>), ClientError>> + Send + 'a>,
>;

/// A node in this process.
pub trait LocalNode: Debug + Send + Sync {
    /// Answers a request the way a daemon does.
    fn ask(&self, request: Request) -> Answer<'_>;
}

/// Tells what has changed. Dropping it ends the subscription.
pub trait Topics: Debug + Send {
    /// Waits for the next change. `None` means that there will be no more. Nothing is lost if
    /// this is cancelled.
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<Topic>> + Send + '_>>;
}
