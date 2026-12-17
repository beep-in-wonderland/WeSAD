pub(crate) mod read;
pub(crate) mod schema;
pub(crate) mod write;

use crate::errors;
use crate::logging::*;
use crate::path::{Path, PathBuf};
use crate::sqlite::{self, Connection};

pub const TAB_WEBHOOKS: &str = "webhooks";
pub const COL_WEBHOOK_NAME: &str = "webhook";
pub const COL_WEBHOOK_URL: &str = "url";
pub const COL_WEBHOOK_TYPE: &str = "webhook_type";
pub const COL_PATH: &str = "path";
pub const COL_PERIOD: &str = "period";
pub const COL_ORPHANED: &str = "orphaned";
pub const COL_MESSAGE_ID: &str = "messageId";
pub const COL_LAST: &str = "last";

pub const TAB_TAGS: &str = "tags";
pub const COL_WEBHOOK_TAG: &str = "tag";
pub const COL_WEBHOOK_TAG_VALUE: &str = "value";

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
