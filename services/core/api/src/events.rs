use std::{
    convert::Infallible,
    pin::Pin,
    task::{Context, Poll},
    time::Duration,
};

use axum::{
    body::{Body, Bytes},
    response::{
        Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use futures_util::{Stream, StreamExt, stream};
use http_body::{Body as HttpBody, Frame, SizeHint};
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, watch};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Topic {
    Partners,
    Inventory,
    Sales,
    Purchasing,
    Finance,
    Studio,
    Organizer,
    Users,
}

#[derive(Clone)]
pub struct Events {
    topics: broadcast::Sender<Topic>,
    closing: watch::Sender<bool>,
}

impl Default for Events {
    fn default() -> Self {
        Self {
            topics: broadcast::channel(256).0,
            closing: watch::channel(false).0,
        }
    }
}

impl Events {
    pub fn close(&self) {
        self.closing.send_replace(true);
    }

    pub(crate) fn publish(&self, topic: Topic) {
        let _ = self.topics.send(topic);
    }

    pub(crate) fn publish_after_commit(
        &self,
        tx: &kemxtri_postgres::Tx<'_>,
        topics: &'static [Topic],
    ) {
        let events = self.clone();
        tx.after_commit(move || {
            for &topic in topics {
                events.publish(topic);
            }
        });
    }

    pub(crate) fn notify_after(self, response: Response, topics: &'static [Topic]) -> Response {
        if topics.is_empty() {
            return response;
        }
        let (parts, body) = response.into_parts();
        Response::from_parts(
            parts,
            Body::new(NotifyingBody {
                body,
                events: self,
                topics,
            }),
        )
    }

    /// Streams change events until the server closes or `until` completes.
    pub(crate) fn stream<F, Check, Checked>(
        &self,
        until: F,
        may_deliver: Check,
    ) -> Sse<impl Stream<Item = Result<Event, Infallible>> + use<F, Check, Checked>>
    where
        F: Future<Output = ()> + Send + 'static,
        Check: FnMut() -> Checked + Send + 'static,
        Checked: Future<Output = bool> + Send + 'static,
    {
        let mut may_deliver = may_deliver;
        let initial = stream::once(async { Ok(Event::default().retry(Duration::from_secs(3))) });
        let topics = stream::unfold(
            (self.topics.subscribe(), self.closing.subscribe()),
            |(mut topics, mut closing)| async move {
                let topic = tokio::select! {
                    // A gap from a lagging receiver ends the stream so the client refreshes.
                    result = topics.recv() => result.ok()?,
                    _ = closing.wait_for(|value| *value) => return None,
                };
                let event = Event::default()
                    .event("changed")
                    .json_data(serde_json::json!({ "topic": topic }))
                    .expect("a Topic is always JSON-serializable");
                Some((Ok(event), (topics, closing)))
            },
        )
        .take_while(move |_| may_deliver());
        Sse::new(initial.chain(topics).take_until(until)).keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(25))
                .text("heartbeat"),
        )
    }
}

struct NotifyingBody {
    body: Body,
    events: Events,
    topics: &'static [Topic],
}

impl HttpBody for NotifyingBody {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        Pin::new(&mut self.body).poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

impl Drop for NotifyingBody {
    fn drop(&mut self) {
        // Relinquishing the reply also covers a caller that disconnected after commit.
        for &topic in self.topics {
            let _ = self.events.topics.send(topic);
        }
    }
}
