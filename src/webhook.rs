use super::*;
use std::fmt;
use std::ops::{Add, Deref};

pub(crate) trait WriteToWebhooks {
    /// Writes the webhook into the database, updating in-place if it already
    /// exists.
    fn write_to_webhooks_table(&self, session: &database::Session) -> Result<(), errors::Error>;
}

pub(crate) trait WriteToTags {
    fn write_to_tags_table(
        &self,
        tags: &[String],
        session: &database::Session,
    ) -> Result<(), errors::Error>;
}

pub(crate) trait WebhookDescriptor {
    fn get_name(&self) -> &String;
    fn get_path(&self) -> &String;
    fn get_url(&self) -> &String;
    fn get_type(&self) -> WebhookType;
}

#[derive(Debug, PartialEq, Clone)]
pub(crate) struct StatusDescriptor {
    name: String,
    url: String,
    path: String,
    period: webhook::Period,
    last: Option<i64>,
    msg_id: Option<String>,
}

impl StatusDescriptor {
    pub fn should_update(&self, now: &i64) -> bool {
        if let Some(prior) = self.last {
            *now > (prior + self.period.get())
        } else {
            false
        }
    }
}

impl StatusDescriptor {
    pub fn new(
        name: String,
        url: String,
        path: String,
        period: Period,
        last: Option<i64>,
        msg_id: Option<String>,
    ) -> Self {
        StatusDescriptor {
            name,
            url,
            path,
            period,
            last,
            msg_id,
        }
    }

    pub fn get_period(&self) -> &Period {
        &self.period
    }

    pub fn get_last(&self) -> &Option<i64> {
        &self.last
    }

    pub fn get_msgid(&self) -> &Option<String> {
        &self.msg_id
    }
}

impl WebhookDescriptor for StatusDescriptor {
    fn get_name(&self) -> &String {
        &self.name
    }

    fn get_path(&self) -> &String {
        &self.path
    }

    fn get_url(&self) -> &String {
        &self.url
    }

    fn get_type(&self) -> WebhookType {
        WebhookType::Status
    }
}

#[derive(Debug, PartialEq, Clone)]
pub(crate) struct AlertDescriptor {
    name: String,
    url: String,
    path: String,
}

impl AlertDescriptor {
    pub fn new(name: String, url: String, path: String) -> Self {
        AlertDescriptor { name, url, path }
    }
}

impl WebhookDescriptor for AlertDescriptor {
    fn get_name(&self) -> &String {
        &self.name
    }

    fn get_path(&self) -> &String {
        &self.path
    }

    fn get_url(&self) -> &String {
        &self.url
    }

    fn get_type(&self) -> WebhookType {
        WebhookType::Alert
    }
}

#[derive(Debug, PartialEq, Clone)]
pub enum WebhookType {
    Status,
    Alert,
}

impl FromStr for WebhookType {
    type Err = ();

    fn from_str(str: &str) -> Result<WebhookType, Self::Err> {
        match str.to_string().to_lowercase().trim() {
            "status" => Ok(WebhookType::Status),
            "alert" => Ok(WebhookType::Alert),
            _ => Err(()),
        }
    }
}

impl Display for WebhookType {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            WebhookType::Alert => write!(f, "alert"),
            WebhookType::Status => write!(f, "status"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Period {
    value: i64,
}

impl Period {
    pub(super) fn from_millis(ms: i64) -> Self {
        Self { value: ms }
    }

    pub(super) fn from_secs(s: i64) -> Self {
        Self { value: s * 1000 }
    }

    pub(super) fn from_mins(m: i64) -> Self {
        Self {
            value: m * 1000 * 60,
        }
    }

    pub(super) fn from_hrs(h: i64) -> Self {
        Self {
            value: h * 1000 * 60 * 60,
        }
    }

    pub(super) fn from_type_value(increment: &str, val: i64) -> Self {
        match increment.to_lowercase().trim() {
            "milliseconds" => Period::from_millis(val),
            "seconds" => Period::from_secs(val),
            "minutes" => Period::from_mins(val), // Convert minutes to seconds
            "hours" => Period::from_hrs(val),    // Convert hours to seconds
            _ => Period::from_secs(0),
        }
    }

    pub(super) fn get(&self) -> i64 {
        self.value
    }
}

impl Deref for Period {
    type Target = i64;
    fn deref(&self) -> &Self::Target {
        &self.value
    }
}

impl From<i64> for Period {
    fn from(value: i64) -> Self {
        Self { value }
    }
}

impl Add<i64> for Period {
    type Output = i64;
    fn add(self, val: i64) -> i64 {
        self.value + val
    }
}

impl Display for Period {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.value)
    }
}
impl PartialEq for Period {
    fn eq(&self, y: &Period) -> bool {
        self.value == y.value
    }
}
