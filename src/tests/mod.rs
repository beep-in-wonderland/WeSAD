/// Helper functions for testing the WeSAD service. Primarily used for
/// creating a testing instance of the service and injecting predictable
/// data.
///
/// Each instance must be separate from each other, with a unique port. When
/// a WeSAD instance is started in testing, it creates an in-memory database
/// and persistent configs are skipped. Instead, the tester is responsible
/// for ensuring that the database is in a testable state prior to beginning.
///
/// tests::utils provides the ability to create a testing instance of WeSAD
///
/// tests::database module provides utilities for injecting data into the
/// running instance of WeSAD
///
/// tests::timeouts provides functions for continuously pinging the WeSAD
/// databases with a set timout, such as waiting to see if a message_id
/// was correctly populated into the database following a Discord API request
use crate as wesad;

use std::sync::Arc;
use std::thread::JoinHandle;

#[cfg(test)]
pub mod utils;

#[cfg(test)]
pub mod database;

#[cfg(test)]
pub mod timeouts;
