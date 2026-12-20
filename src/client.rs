use super::*;

use axum::http::StatusCode;
use json::object;

pub use crate::service::listener::TagValue;

pub struct Client {
    endpoint: String,
}

impl Client {
    pub fn new() -> Result<Self, errors::Error> {
        let endpoint = io::EndpointAddress::default();

        match Client::validate_wesad_listener(&endpoint.get()) {
            Ok(_) => Ok(Client {
                endpoint: endpoint.get(),
            }),
            Err(_) => Err(errors::Error::ClientErr(format!(
                "Could not validate WeSAD listener at http://{}:{}. \
                Please ensure the service is running and the port is reachable.",
                endpoint.get_ip(),
                endpoint.get_port()
            ))),
        }
    }

    pub fn new_from_url_port(url: &str, port: u16) -> Result<Self, errors::Error> {
        let endpoint = format!("{url}:{port}");

        Client::new_from_addr(&endpoint)
    }

    /// Creates a WeSAD client instance using the provided endpoint, with port.
    /// Do not include the `http://`. Example correct usage:
    /// ```
    /// # pub fn main() {
    /// # let mut service = wesad::service::ServiceBuilder::new()
    /// # .with_testing_db()
    /// # .with_endpoint_ip(&wesad::EndpointIP::new("0.0.0.0").unwrap())
    /// # .with_endpoint_port(&wesad::EndpointPort::new(27015))
    /// # .with_logging_level(None)
    /// # .build();
    /// # std::thread::spawn(move || service.run().unwrap());
    /// # std::thread::sleep(std::time::Duration::from_secs(1));
    /// let client = wesad::client::Client::new_from_addr("localhost:27015");
    /// # }
    /// ```
    pub fn new_from_addr(endpoint: &str) -> Result<Self, errors::Error> {
        match Client::validate_wesad_listener(endpoint) {
            Ok(_) => Ok(Client {
                endpoint: endpoint.to_string(),
            }),
            Err(_) => Err(errors::Error::ClientErr(format!(
                "Could not validate WeSAD listener at {}. \
                Please ensure the service is running and the port is reachable.",
                endpoint
            ))),
        }
    }

    /// Send tags to the running WeSAD instance. Tags should be provided as a Vec
    /// of TagValue objects. This method does NOT directly trigger any webhook
    /// updates on its own.
    ///
    /// This function will attempt to update the WeSAD server pointed to by this
    /// client instance. Under the hood, it is sending an HTTP POST with the tag
    /// data to the `/tags/{webhook}` API endpoint.
    pub fn send_tags(&self, webhook: &str, tags: Vec<service::listener::TagValue>) {
        let mut json = Client::build_json_status_template(webhook);
        json["content"] = json::array![];

        for pl in tags {
            let tag = object! {tag : pl.tag, value : pl.value};
            json["content"].push(tag).unwrap();
        }

        self.post_tags_to_wesad(webhook, json.dump());
    }

    pub fn send_alert(&self, webhook: &str, content: &str) {
        let mut url = self.endpoint.clone();
        url.insert_str(0, "http://");
        url.push_str("/alerts/");
        url.push_str(webhook);

        debug!("Client::send_alert called to url: {url}");
        let payload = object! {
            webhook: webhook,
            content: content
        };

        let resp = reqwest::blocking::Client::new()
            .post(url)
            .header("Content-Type", "application/json")
            .body(payload.dump())
            .send()
            .unwrap()
            .text()
            .unwrap();

        info!("{}", resp);
    }

    fn post_tags_to_wesad(&self, webhook: &str, payload: String) {
        println!("{}", payload);
        let mut url = self.endpoint.clone();
        url.insert_str(0, "http://");
        url.push_str("/tags/");
        url.push_str(webhook);

        debug!("Client::post_tags called to url: {url}");

        let resp = reqwest::blocking::Client::new()
            .post(url)
            .header("Content-Type", "application/json")
            .body(payload)
            .send()
            .unwrap()
            .text()
            .unwrap();

        info!("{}", resp);
    }

    fn build_json_status_template(webhook: &str) -> json::JsonValue {
        json::object! {
            webhook: webhook,
            update_type: "status"
        }
    }

    fn validate_wesad_listener(endpoint: &str) -> Result<StatusCode, errors::Error> {
        let url = format!("http://{endpoint}/util/health");

        debug!("GET to url: {url}");
        let resp = reqwest::blocking::Client::new().get(url).send()?;

        Ok(resp.status())
    }
}
