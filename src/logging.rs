use super::*;

// This use statement deliberately pulls all the macros into scope so
// that other modules can simply `use crate::logging::*;` to do the same.
pub use log::{Level, debug, error, info, warn};

pub fn init_logger(log_level: &Level) {
    fern::Dispatch::new()
        .format(|out, message, record| {
            out.finish(format_args!(
                "[{}][{}] {}",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                record.level(),
                message
            ))
        })
        .level(log_level.to_level_filter())
        .chain(std::io::stdout())
        .apply()
        .unwrap();

    debug!("Logger initialized")
}

