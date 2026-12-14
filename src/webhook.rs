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

    pub(super) fn from_seconds(s: i64) -> Self {
        Self { value: s * 1000 }
    }

    pub(super) fn from_minutes(m: i64) -> Self {
        Self {
            value: m * 1000 * 60,
        }
    }

    pub(super) fn from_hours(h: i64) -> Self {
        Self {
            value: h * 1000 * 60 * 60,
        }
    }

    pub(super) fn from_type_value(increment: &str, val: i64) -> Option<Self> {
        match increment.to_lowercase().trim() {
            "milliseconds" => Some(Period::from_millis(val)),
            "seconds" => Some(Period::from_seconds(val)),
            "minutes" => Some(Period::from_minutes(val)), // Convert minutes to seconds
            "hours" => Some(Period::from_hours(val)),     // Convert hours to seconds
            _ => None,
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

#[cfg(test)]
mod tests {
    use crate::webhook::Period;

    #[test]
    fn period_from_millis() {
        assert_eq!(Period::from_millis(1500).get(), 1500);
    }

    #[test]
    fn period_from_secs() {
        assert_eq!(Period::from_seconds(1500).get(), 1500 * 1000);
    }

    #[test]
    fn period_from_minutes() {
        assert_eq!(Period::from_minutes(2).get(), 2 * 1000 * 60);
    }

    #[test]
    fn period_from_hours() {
        assert_eq!(Period::from_hours(3).get(), 3 * 1000 * 60 * 60);
    }

    #[test]
    fn period_deref() {
        assert_eq!(*Period::from_seconds(3), 3000);
    }

    #[test]
    fn period_from_type_empty() {
        assert_eq!(Period::from_type_value("meow", 3), None);
    }

    #[test]
    fn period_from_type_millis() {
        assert_eq!(
            Period::from_type_value("milliseconds", 1500).unwrap().get(),
            1500
        );
    }

    #[test]
    fn period_from_type_secs() {
        assert_eq!(
            Period::from_type_value("seconds", 1500).unwrap().get(),
            1500 * 1000
        );
    }

    #[test]
    fn period_from_type_minutes() {
        assert_eq!(
            Period::from_type_value("minutes", 2).unwrap().get(),
            2 * 1000 * 60
        );
    }

    #[test]
    fn period_from_type_hours() {
        assert_eq!(
            Period::from_type_value("hours", 3).unwrap().get(),
            3 * 1000 * 60 * 60
        );
    }
}
