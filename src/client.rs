use super::*;
use crate::axum::http::StatusCode;
use crate::json::object;

pub use crate::service::listener::TagValue;

pub struct Client {
    endpoint: String,
}

impl Client {
    pub fn new() -> Result<Self, errors::Error> {
        let endpoint = io::EndpointAddress::default();

        match Client::validate_wesad_listener(&endpoint) {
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

    pub fn new_from_url(
        ip: &io::EndpointIP,
        port: &io::EndpointPort,
    ) -> Result<Self, errors::Error> {
        let endpoint = io::EndpointAddress::new(ip, port);

        match Client::validate_wesad_listener(&endpoint) {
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

    pub fn send_tags<S: Into<String>>(&self, webhook: S, tags: Vec<service::listener::TagValue>) {
        let mut json = Client::build_json_status_template(webhook.into());
        json["content"] = json::array![];

        for pl in tags {
            let tag = object! {tag : pl.tag, value : pl.value};
            json["content"].push(tag).unwrap();
        }
        println!("dump: {}", json.dump());

        self.send_status_update(json.dump());
    }

    pub fn send_alert<S: Into<String>>(&self, webhook: S, content: S) {
        let mut url = self.endpoint.clone();
        url.push_str("/alert");

        let payload = object! {
            webhook: webhook.into(),
            content: content.into()
        };

        let resp = reqwest::blocking::Client::new()
            .post(url)
            .header("Content-Type", "application/json")
            .body(payload.dump())
            .send()
            .unwrap()
            .text()
            .unwrap();

        println!("{}", resp);
    }

    fn send_status_update(&self, payload: String) {
        println!("{}", payload);
        let mut url = self.endpoint.clone();
        url.push_str("/status");

        let resp = reqwest::blocking::Client::new()
            .post(url)
            .header("Content-Type", "application/json")
            .body(payload)
            .send()
            .unwrap()
            .text()
            .unwrap();

        println!("{}", resp);
    }

    fn build_json_status_template(webhook: String) -> json::JsonValue {
        json::object! {
            webhook: webhook,
            update_type: "status"
        }
    }

    fn validate_wesad_listener(addr: &io::EndpointAddress) -> Result<StatusCode, errors::Error> {
        let mut url: String = addr.get();
        url.push_str("/health");

        let resp = reqwest::blocking::Client::new().get(url).send()?;

        Ok(resp.status())
    }
}
