use super::*;
use std::fmt;
use std::ops::Add;

pub struct Status {
    pub name: String,
    pub url: String,
    pub path: String,
    pub webhook_type: webhook::WebhookType,
    pub period: webhook::Period,
    pub last: i64,
    pub msg_id: Option<String>,
}

impl Status {
    pub fn should_update(&self, now: &i64) -> bool {
        *now > (self.last + self.period.get())
    }
}

#[derive(Debug, PartialEq, Clone)]
pub enum WebhookType {
    STATUS,
    ALERT,
}

impl FromStr for WebhookType {
    type Err = ();

    fn from_str(str: &str) -> Result<WebhookType, Self::Err> {
        match str.to_string().to_lowercase().trim() {
            "status" => Ok(WebhookType::STATUS),
            "alert" => Ok(WebhookType::ALERT),
            _ => Err(()),
        }
    }
}

impl Display for WebhookType {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            WebhookType::ALERT => write!(f, "alert"),
            WebhookType::STATUS => write!(f, "status"),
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

    pub(super) fn from_type_value(increment: &String, val: i64) -> Self {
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

impl From<i64> for Period {
    fn from(value: i64) -> Self {
        Self { value: value }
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
