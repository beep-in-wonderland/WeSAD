use thiserror;

pub(crate) const WEBHOOK_LAST: &str = "'webhook.last' should always \
    be initialized as 0 in the db. Webhook updates are supposed to \
    leave the current value of 'last' untouched. There should \
    never be a case where the parse for 'webhook.last' can fail.";

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("sqlite failed: {0}")]
    SqliteErr(#[from] sqlite::Error),

    #[error("std io error: {0}")]
    StdIoErr(#[from] std::io::Error),

    #[error("regex error: {0}")]
    RegexErr(#[from] fancy_regex::Error),

    #[error("Json error: {0}")]
    JsonErr(#[from] json::Error),

    #[error("Reqwest Error: {0}")]
    ReqwErr(#[from] reqwest::Error),

    #[error("Parsing Error: {0}")]
    ParseIntErr(#[from] std::num::ParseIntError),

    #[error("HTTP Error: {0}")]
    HttpErr(String),

    #[error("Config Error: {0}")]
    ConfigErr(String),

    #[error("Client Error: {0}")]
    ClientErr(String),

    #[error("Endpoint Error: {0}")]
    EndpointErr(String),

    #[error("Database error: {0}")]
    DatabaseErr(String),
}
