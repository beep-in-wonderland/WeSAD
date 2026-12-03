// standard library imports
use std::collections::HashMap;
use std::env::current_dir;
use std::fmt::Display;
use std::fs::{File, exists, read_dir};
use std::io::{Read, Write};
use std::ops::Not;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};

// all crates for the project
use axum;
use chrono; // timing
use directories;
use fancy_regex;
use fern; // logging
use json; // parsing config files
use reqwest;
use serde;
use sqlite; // managing persistent data
use thiserror; // error macros

pub mod client;
mod database;
pub mod errors;
pub mod io;
pub mod logging;
pub mod service;
mod webhook;
