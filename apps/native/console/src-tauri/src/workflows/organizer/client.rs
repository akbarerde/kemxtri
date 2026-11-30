use std::{
    io::{self, Read, Write},
    time::Duration,
};

use kemxtri_kernel::message::Message;
use kemxtri_organizer_core::protocol::Ping;
use serde::de::DeserializeOwned;
use ureq::{Agent, Body, Error, http::Response};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const STALL_TIMEOUT: Duration = Duration::from_secs(30);

pub(crate) struct OrganizerClient<'a> {
    agent: Agent,
    origin: &'a str,
    authorization: String,
}

impl<'a> OrganizerClient<'a> {
    pub(crate) fn new(connection: &'a (String, String)) -> Self {
        let agent = Agent::config_builder()
            .user_agent(concat!("KEMXTRI-Console/", env!("CARGO_PKG_VERSION")))
            .timeout_global(Some(REQUEST_TIMEOUT))
            .max_redirects(0)
            .build()
            .into();
        Self {
            agent,
            origin: &connection.0,
            authorization: format!("Bearer {}", connection.1),
        }
    }

    pub(crate) fn ping(&self) -> Result<Ping, Message> {
        self.get_json("ping")
    }

    pub(crate) fn get_json<T: DeserializeOwned>(&self, endpoint: &str) -> Result<T, Message> {
        self.get(endpoint)?
            .body_mut()
            .read_json()
            .map_err(request_error)
    }

    pub(crate) fn download(
        &self,
        endpoint: &str,
        output: &mut impl Write,
        size: u64,
    ) -> Result<(), Message> {
        // Archives can take minutes on a slow link: no total limit, but a stalled read still fails.
        let response = self
            .agent
            .get(self.url(endpoint))
            .config()
            .timeout_global(None)
            .timeout_connect(Some(REQUEST_TIMEOUT))
            .timeout_recv_response(Some(REQUEST_TIMEOUT))
            .timeout_per_read(Some(STALL_TIMEOUT))
            .build()
            .header("Authorization", self.authorization.as_str())
            .call()
            .map_err(request_error)?;
        let mut response = ok(response)?;
        let mut reader = response.body_mut().as_reader().take(size.saturating_add(1));
        let written = io::copy(&mut reader, output)
            .map_err(|_| Message::new("error.organizer.backupTransfer"))?;
        if written != size {
            return Err(Message::new("error.organizer.backupTransfer"));
        }
        Ok(())
    }

    fn get(&self, endpoint: &str) -> Result<Response<Body>, Message> {
        let response = self
            .agent
            .get(self.url(endpoint))
            .header("Authorization", self.authorization.as_str())
            .call()
            .map_err(request_error)?;
        ok(response)
    }

    pub(crate) fn publish_prices(&self, body: &str) -> Result<(), Message> {
        let response = self
            .agent
            .post(self.url("prices"))
            .header("Authorization", self.authorization.as_str())
            .header("Content-Type", "application/json")
            .send(body)
            .map_err(request_error)?;
        if response.status() != 204 {
            return Err(Message::new("error.organizer.response"));
        }
        Ok(())
    }

    fn url(&self, endpoint: &str) -> String {
        format!("{}/api/console/{endpoint}", self.origin)
    }
}

fn ok(response: Response<Body>) -> Result<Response<Body>, Message> {
    if response.status() != 200 {
        return Err(Message::new("error.organizer.response"));
    }
    Ok(response)
}

fn request_error(error: Error) -> Message {
    Message::new(match error {
        Error::StatusCode(401) => "error.organizer.deviceRejected",
        Error::StatusCode(409) => "error.organizer.priceVersionStale",
        Error::StatusCode(422) => "error.organizer.priceTable",
        Error::StatusCode(_) => "error.organizer.response",
        Error::Timeout(_) => "error.organizer.requestTimeout",
        Error::Json(_) => "error.organizer.response",
        _ => "error.organizer.unreachable",
    })
}
