//! How requests reach a node, whether they come through the control channel or from the
//! program it runs in.

use std::{future::Future, pin::Pin};

use rclinc_client::{Answer, ClientError, LocalNode, Request, Response, Topic, Topics};
use tokio::{
    sync::{mpsc, oneshot},
    time::timeout,
};

use crate::subscribers::{Queue, Subscribers};

/// A request waiting for the node to answer it.
pub type PendingRequest = (Request, oneshot::Sender<Response>);

/// Passes requests to a node. Clones go to the same one.
#[derive(Debug, Clone)]
pub struct Requests {
    sender: mpsc::Sender<PendingRequest>,
    subscribers: Subscribers,
}

impl Requests {
    /// For the node that takes the requests of `sender` and tells `subscribers` what changes.
    pub fn new(sender: mpsc::Sender<PendingRequest>, subscribers: Subscribers) -> Self {
        Self {
            sender,
            subscribers,
        }
    }

    /// Gets the answer to a request. After [`Response::Subscribed`], the queue has everything
    /// that changes from then on.
    pub async fn ask(&self, request: Request) -> Result<(Response, Option<Queue>), ClientError> {
        // From here on nothing is missed: the node compares with the state in which it finds
        // the request below.
        let mut queue = None;
        if let Request::Subscribe { notifies } = request {
            queue = self.subscribers.add(notifies);
            if queue.is_none() {
                let reason = "too many programs are watching the daemon already".to_owned();
                return Ok((Response::Failed(reason), None));
            }
        }
        let patience = request.patience();
        let (sender, response) = oneshot::channel();
        let sent = self.sender.send((request, sender)).await;
        sent.map_err(|_| ClientError::NotRunning)?;
        let response = timeout(patience, response).await;
        let response = response
            .map_err(|_| ClientError::Timeout)?
            .map_err(|_| ClientError::NotRunning)?;
        let events = queue.as_ref().map(Queue::events);
        let response = events.map_or(response, |events| Response::Subscribed { events });
        Ok((response, queue))
    }
}

impl LocalNode for Requests {
    fn ask(&self, request: Request) -> Answer<'_> {
        Box::pin(async move {
            let (response, queue) = Requests::ask(self, request).await?;
            let topics = queue.map(|queue| Box::new(queue) as Box<dyn Topics>);
            Ok((response, topics))
        })
    }
}

impl Topics for Queue {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<Topic>> + Send + '_>> {
        Box::pin(Queue::next(self))
    }
}
