/// Helper functions for testing the WeSAD service. Primarily used for
/// creating a testing instance of the service and injecting predictable
/// data.
///
/// Each instance must be separate from each other, with a unique port. When
/// a WeSAD instance is started in testing, it creates an in-memory database
/// and persistent configs are skipped. Instead, the tester is responsible
/// for ensuring that the database is in a testable state prior to beginning.
///
/// To that end, this section of the crate provides utilities for creating
/// the testable state on which the rest of the service can be tested.
use crate as wesad;

use std::sync::Arc;
use std::thread::JoinHandle;

#[cfg(test)]
pub mod utils;

#[cfg(test)]
pub mod database;

#[cfg(test)]
pub mod timeouts;
