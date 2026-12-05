use std::error;
// standard library imports
use std::env::args;
use std::str::FromStr;

// lib import
use wesad::{self, logging::Level};

const HELP_TEXT: &str = r#"Usage: wesad [OPTION]
Example: wesad -l warn

Options:
    -i, --init              Service initialization only. Creates the required
                                directories and then exits.
    -l, --log-level [level] The logging level for terminal output and
                                the generated log file.
                                Options: error, warn, info, debug.

Starts a webserver which listens for data tag updates from external programs via
HTTP request or this crate's client API. Please visit the github page for more
information (https://github.com/beep-in-wonderland/WeSAD).
"#;

// Public struct to hold all args passed during CLI initialization 
// of the service.
pub struct CLIArgs {
    log_level: Level,
    init_only: bool,
    help: bool,
}

impl Default for CLIArgs {
    fn default() -> Self {
        Self {
            log_level: Level::Info,
            init_only: false,
            help: false,
        }
    }
}

fn main() -> () {
    // Allow the CLI args to be mutable in case these require adjustment during 
    // runtime via user input.
    let cli_args = parse_cli_args().unwrap();

    // If the help option was listed, ignore the rest of the options.
    // Print the help text and exit early.
    if cli_args.help {
        print_help_text();
        return;
    }

    // Initialize the service
    let mut service = wesad::service::Service::new(&cli_args.log_level)
        .expect("An unexpected error occurred initializing the service.");

    // Exit early if we are only initializing the directories and files
    if cli_args.init_only {
        return;
    }

    // Otherwise, enter and run the service.
    service.run().expect("Somethin real bad happened");
}

fn parse_cli_args() -> Result<CLIArgs, Box<dyn error::Error>> {
    let mut cli_args = CLIArgs::default();

    let args: Vec<String> = args().collect();

    // Main argument loop - iterating in keyword pairs
    for i in 1..args.len() {
        match args[i].as_str() {
            "-l" | "--log-level" => {
                if i < args.len() {
                    cli_args.log_level = log::Level::from_str(&args[i + 1])
                        .expect("Error - Invalid Log Level. Please select from \
                            ERROR, WARN, INFO, DEBUG",
                    );
                }
            },
            
            "-i" | "--init" => cli_args.init_only = true,

            "-h" | "--help" => cli_args.help = true,
            _ => (),
        };
    }

    Ok(cli_args)
}

fn print_help_text() -> () {
    println!("{HELP_TEXT}");
}
