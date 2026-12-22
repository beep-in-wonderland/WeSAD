use std::error;
// standard library imports
use std::env::args;
use std::str::FromStr;

// lib import
use wesad::{
    self,
    errors::Error::{DatabaseErr, SqliteErr},
    logging::Level,
};

const HELP_TEXT: &str = r#"Usage: wesad [OPTION]
Example: wesad -l warn

Options:
    -i, --init              Service initialization only. Creates the required
                                directories and then exits.
    -l, --log-level [level] The logging level for terminal output and
                                the generated log file.
                                Options: error, warn, info, debug.
    -u, --url [ipv4]        The ipv4 address to bind to, default "0.0.0.0".
    -p, --port [port]       The port to bind to 1-65535. Default 22000.

Starts a webserver which listens for data tag updates from external programs via
HTTP request or this crate's client API. Please visit the github page for more
information (https://github.com/beep-in-wonderland/WeSAD).
"#;

// Public struct to hold all args passed during CLI initialization
// of the service.
pub struct CLIArgs {
    log_level: Level,
    init_only: bool,
    ip: wesad::EndpointIP,
    port: wesad::EndpointPort,
    help: bool,
}

impl Default for CLIArgs {
    fn default() -> Self {
        Self {
            log_level: Level::Warn,
            init_only: false,
            ip: wesad::EndpointIP::new("0.0.0.0").expect("valid ip"),
            port: wesad::EndpointPort::new(22000),
            help: false,
        }
    }
}

fn main() {
    // Allow the CLI args to be mutable in case these require adjustment during
    // runtime via user input.
    let cli_args = parse_cli_args().unwrap();

    // If the help option was listed, ignore the rest of the options.
    // Print the help text and exit early.
    if cli_args.help {
        print_help_text();
        return;
    }

    let service = wesad::service::ServiceBuilder::new()
        .with_logging_level(Some(cli_args.log_level))
        .with_endpoint_ip(&cli_args.ip)
        .with_endpoint_port(&cli_args.port)
        .build();

    // Errors include a string that gets propagated up as needed
    if let Err(e) = service {
        eprintln!("{e}");
        std::process::exit(1);
    }

    // Exit early if we are only initializing the directories and files
    if cli_args.init_only {
        return;
    }

    // Otherwise, enter and run the service.
    let run = service.expect("Just checked for errors above").run();

    match run {
        Ok(_) => unreachable!("The main running process should never exit intentionally"),
        Err(e) => {
            eprintln!("Unexpected fatal error during runtime: {e}");
            std::process::exit(2);
        }
    }
}

fn parse_cli_args() -> Result<CLIArgs, Box<dyn error::Error>> {
    let mut cli_args = CLIArgs::default();

    let args: Vec<String> = args().collect();

    // Main argument loop - iterating in keyword pairs
    for i in 1..args.len() {
        match args[i].as_str() {
            "-l" | "--log-level" => {
                if i < args.len() {
                    cli_args.log_level = log::Level::from_str(&args[i + 1]).expect(
                        "Error - Invalid Log Level. Please select from \
                            ERROR, WARN, INFO, DEBUG",
                    );
                }
            }

            "-i" | "--init" => cli_args.init_only = true,

            "-h" | "--help" => cli_args.help = true,

            "-u" | "--url" => {
                if i >= args.len() {
                    panic!("Missing URL parameter: --url \"0.0.0.0\"");
                }

                cli_args.ip = wesad::EndpointIP::new(&args[i + 1]).expect(
                    "Error - Invalid IP. \
                    Examlpe: \"0.0.0.0\"",
                );
            }

            "-p" | "--port" => {
                // Make sure the argument value is in-bounds
                if i >= args.len() {
                    panic!("Missing port parameter: --port 22000");
                }

                // Try and parse a u16 from the argument value
                let port: u16 = u16::from_str(args[i + 1].as_str()).expect(
                    "Invalid port parameter.\
                    Please enter a digit 0-65535",
                );

                // A valid u16 will be parsed directly into a port
                cli_args.port = wesad::EndpointPort::new(port);
            }

            _ => (),
        };
    }

    Ok(cli_args)
}

fn print_help_text() {
    println!("{HELP_TEXT}");
}
