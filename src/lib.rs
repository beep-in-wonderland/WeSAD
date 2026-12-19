// standard library imports
use std::collections::HashMap;
use std::fmt::Display;
use std::fs::{File, read_dir};
use std::io::{Read, Write};
use std::path;
use std::str::FromStr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use webhook::WebhookDescriptor;

use axum;
use chrono; // timing
use directories;
use fancy_regex;
use fern;
use json; // parsing config files
use reqwest;
use serde;
use sqlite; // managing persistent data
use thiserror; // error macros

pub mod client;
pub(crate) mod database;
pub mod errors;
pub(crate) mod io;
pub mod logging;
pub mod service;
mod webhook;

pub use io::{EndpointAddress, EndpointIP, EndpointPort};
