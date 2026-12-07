use super::*;
use crate::axum::http::StatusCode;
use crate::io::{DEFAULT_ADDR, DEFAULT_PORT};
use crate::json::object;

pub use crate::service::listener::TagValue;

pub struct Client {
    endpoint: String,
}

impl Client {
    pub fn new() -> Result<Self, errors::Error> {
        let endpoint = format!("http://{}:{}", io::DEFAULT_ADDR, io::DEFAULT_PORT);

        match Client::validate_wesad_listener(&endpoint) {
            Ok(_) => Ok(Client { endpoint }),
            Err(_) => Err(errors::Error::ClientErr(format!(
                "Could not validate WeSAD listener at http://{}:{}. \
                Please ensure the service is running and the port is reachable.",
                DEFAULT_ADDR, DEFAULT_PORT
            ))),
        }
    }

    pub fn new_from_url<S>(endpoint: &S) -> Result<Self, errors::Error>
    where
        S: Into<String> + Clone,
    {
        let endpoint_string: String = endpoint.clone().into();
        
        match Client::validate_wesad_listener(&endpoint_string) {
            Ok(_) => Ok(Client {
                endpoint: endpoint_string,
            }),
            Err(_) => Err(errors::Error::ClientErr(format!(
                "Could not validate WeSAD listener at http://{}:{}. \
                Please ensure the service is running and the port is reachable.",
                DEFAULT_ADDR, DEFAULT_PORT
            ))),
        }
    }

    pub fn send_tags<S: Into<String>>(&self, webhook: S, tags: Vec<service::listener::TagValue>)
    {
        let mut json = Client::build_json_status_template(webhook.into());
        json["content"] = json::array![];

        for pl in tags {
            let tag = object! {tag : pl.tag, value : pl.value};
            json["content"].push(tag).unwrap();
        }
        println!("dump: {}", &json.dump());

        self.send_status_update(json.dump());
    }

    pub fn send_alert<S: Into<String>>(&self, webhook: S, content: S) {
        let mut url = self.endpoint.clone();
        url.push_str("/alert");

        let payload = object!{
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
        println!("{}", &payload);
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
        let json = json::object! {
            webhook: webhook,
            update_type: "status"
        };

        return json;
    }

    fn validate_wesad_listener<S>(addr: &S) -> Result<StatusCode, errors::Error>
    where
        S: Into<String> + Clone
    {
        let mut url: String = addr.clone().into();
        url.push_str("/health");

        let resp = reqwest::blocking::Client::new().get(url).send()?;

        Ok(resp.status())
    }

}
