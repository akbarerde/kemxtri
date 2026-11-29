use std::time::Duration;

use kemxtri_kernel::message::Message;
use kemxtri_portal_core::protocol::Ping;
use ureq::{Agent, Error};

pub(crate) struct PortalClient<'a> {
    agent: Agent,
    origin: &'a str,
    authorization: String,
}

impl<'a> PortalClient<'a> {
    pub(crate) fn new(connection: &'a (String, String)) -> Self {
        let agent = Agent::config_builder()
            .user_agent(concat!("KEMXTRI-Console/", env!("CARGO_PKG_VERSION")))
            .timeout_global(Some(Duration::from_secs(15)))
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
        let mut response = self
            .agent
            .get(self.url("ping"))
            .header("Authorization", self.authorization.as_str())
            .call()
            .map_err(request_error)?;
        if response.status() != 200 {
            return Err(Message::new("error.portal.response"));
        }
        response.body_mut().read_json().map_err(request_error)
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
            return Err(Message::new("error.portal.response"));
        }
        Ok(())
    }

    fn url(&self, endpoint: &str) -> String {
        format!("{}/api/console/{endpoint}", self.origin)
    }
}

fn request_error(error: Error) -> Message {
    Message::new(match error {
        Error::StatusCode(401) => "error.portal.deviceRejected",
        Error::StatusCode(422) => "error.portal.priceTable",
        Error::StatusCode(_) => "error.portal.response",
        Error::Timeout(_) => "error.portal.requestTimeout",
        Error::Json(_) => "error.portal.response",
        _ => "error.portal.unreachable",
    })
}
