pub(crate) mod read;
pub(crate) mod schema;
pub(crate) mod write;

use crate::errors;
use crate::logging::*;
use crate::path::{Path, PathBuf};
use serde::Deserialize;
use sqlite::{self, Connection};
use std::fmt::Display;

const TAB_WEBHOOKS: &str = "webhooks";
const COL_WEBHOOK_NAME: &str = "webhook";
const COL_WEBHOOK_URL: &str = "url";
const COL_WEBHOOK_TYPE: &str = "webhook_type";
const COL_PATH: &str = "path";
const COL_PERIOD: &str = "period";
const COL_ORPHANED: &str = "orphaned";
const COL_MESSAGE_ID: &str = "messageId";
const COL_LAST: &str = "last";

const TAB_TAGS: &str = "tags";
const COL_WEBHOOK_TAG: &str = "tag";
const COL_WEBHOOK_TAG_VALUE: &str = "value";

#[allow(dead_code)]
pub enum Tables {
    Webhooks,
    Tags,
}

impl Display for Tables {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match &self {
            Self::Webhooks => TAB_WEBHOOKS,
            Self::Tags => TAB_TAGS,
        };

        write!(f, "{}", s)
    }
}

#[allow(dead_code)]
pub enum WebhookColumns {
    Id,
    Webhook,
    Url,
    Type,
    Path,
    Period,
    MessageId,
    Last,
    Orhpaned,
}

impl Display for WebhookColumns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match &self {
            Self::Id => "id",
            Self::Webhook => COL_WEBHOOK_NAME,
            Self::Url => COL_WEBHOOK_URL,
            Self::Type => COL_WEBHOOK_TYPE,
            Self::Path => COL_PATH,
            Self::Period => COL_PERIOD,
            Self::MessageId => COL_MESSAGE_ID,
            Self::Last => COL_LAST,
            Self::Orhpaned => COL_ORPHANED,
        };

        write!(f, "{}", s)
    }
}

#[allow(dead_code)]
pub enum TagColumns {
    Id,
    Webhook,
    Tag,
    Value,
    Orphaned,
}

impl Display for TagColumns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match &self {
            Self::Id => "id",
            Self::Webhook => COL_WEBHOOK_NAME,
            Self::Tag => COL_WEBHOOK_TAG,
            Self::Value => COL_WEBHOOK_TAG_VALUE,
            Self::Orphaned => COL_ORPHANED,
        };

        write!(f, "{}", s)
    }
}

#[derive(Deserialize)]
pub struct TagValue {
    pub tag: String,
    pub value: String,
}

impl TagValue {
    pub fn new(tag: &str, value: &str) -> Self {
        TagValue {
            tag: tag.to_string(),
            value: value.to_string(),
        }
    }
}

pub struct Session {
    connection: sqlite::Connection,
}

impl Session {
    /// Check for existing `wesad.db` file and create a new one if none is found. This
    /// function does not perform any validation on the database contents. It only
    /// establishes the connection and returns the object through which the database
    /// can be accessed.
    pub(super) fn init(persist_dir: &Path) -> Result<Self, errors::Error> {
        let db_path: &PathBuf = &persist_dir.join("wesad.db");
        let connection = Session::open_db_at_path(db_path)?;

        debug!("Database initialization complete");
        Ok(Self { connection })
    }

    pub(crate) fn from_test_handle(db: sqlite::Connection) -> Result<Self, errors::Error> {
        schema::create_webhook_parent_table(&db)?;
        schema::create_tag_table(&db)?;

        Ok(Self { connection: db })
    }

    pub fn _init_from_path(path_str: &str) -> Result<Self, errors::Error> {
        let db_path: &PathBuf = &PathBuf::from(path_str);
        let connection: Connection = Session::open_db_at_path(db_path)?;

        debug!("Database initialization complete");
        Ok(Self { connection })
    }

    pub fn get_connection(&self) -> &sqlite::Connection {
        &self.connection
    }

    fn open_db_at_path(db_path: &PathBuf) -> Result<Connection, errors::Error> {
        if Path::exists(db_path) {
            schema::init_db_from_existing(db_path)
        } else {
            debug!("No existing database found... Building from fresh.");
            schema::init_db_from_fresh(db_path)
        }
    }
}
