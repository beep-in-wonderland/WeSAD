use super::*;

use crate::File;
use crate::Write;
use crate::logging::*;
use json::{self, JsonValue};
use std::ops::Not;

use crate::errors::Error::*;
use crate::path::{Path, PathBuf};
use crate::webhook::WriteToTags;
use crate::webhook::WriteToWebhooks;
use fancy_regex::{Captures, Regex};

pub const ETC_PATH_WEBHOOKS: &str = "webhooks.d";

/// Regex capture which will split a fully qualified file path with extension
/// into three non-overlapping captures:
/// example: ``/this/is/my/file.extension``
/// `dir = /this/is/my/`
/// `name = file`
/// `ext = .extension` - allowed values are '.alert' and '.status'
pub(super) const REGEX_CONF: &str = "(?<dir>^[(?:\\/|\\\\)0-9a-zA-Z_\\-\\. ]+\
            (?:\\.d)?(?:\\/|\\\\))(?<name>[0-9a-zA-Z_\\-. ]+)\
            (?<ext>\\.status|\\.alert)$";
pub(super) const REGEX_TAGS: &str = "(\\$\\$(?<flag>[\\w]+)\\$\\$)";

const REGEX_IP_ADDRESS: &str = "/^(?:(?:25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)\\.){3}\
    (?:25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)$/gm";

#[derive(serde::Deserialize, Default)]
pub struct EndpointAddress {
    ip: EndpointIP,
    port: EndpointPort,
}

impl EndpointAddress {
    pub(super) fn new_from_config(paths: &ProgramPaths) -> Result<Self, errors::Error> {
        let json_str = io::open_as_string(paths.get_etc().to_str().unwrap(), "wesad", ".conf")
            .unwrap_or(
                // If the file wasn't found, generate an empty json str so defaults get populated
                "{\"never gonna\" : \"give you up\"}".to_string(),
            );

        let config =
            json::parse(json_str.as_str()).expect("Either config was found or blank was generated");

        let ip = EndpointIP::parse_ip_from_config(&config)?;
        let port = EndpointPort::parse_port_from_config(&config)?;

        let result = EndpointAddress { ip, port };

        debug!("{}", result);
        Ok(result)
    }

    pub fn new(ip: EndpointIP, port: EndpointPort) -> Self {
        Self { ip, port }
    }

    pub fn get_ip(&self) -> &String {
        self.ip.get()
    }

    pub fn get_port(&self) -> &u16 {
        self.port.get()
    }

    pub fn get(&self) -> String {
        let mut buf = String::new();
        buf.push_str(self.get_ip());
        buf.push(':');
        buf.push_str(self.get_port().to_string().as_str());

        buf
    }

    pub fn set_ip(&mut self, port: u16) {
        self.port = EndpointPort::new(port);
    }
}

impl TryFrom<&str> for EndpointAddress {
    type Error = errors::Error;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let s: Vec<&str> = value.split(':').collect();
        if s.len() >= 2 || s.len() == 0 {
            return Err(EndpointErr(
                "Incorrectly formatted server endpoint. Please check your config.".to_string(),
            ));
        }

        let endpoint_ip = EndpointIP::new(s[0]).ok_or(EndpointErr(
            "Could not parse provided IP. Please check your config.".to_string(),
        ))?;

        let port = s[1].parse::<u16>()?;
        let endpoint_port = EndpointPort::new(port);
        Ok(EndpointAddress::new(endpoint_ip, endpoint_port))
    }
}

impl Display for EndpointAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "RuntimeConfig:
        listener-ip: {}:{}",
            self.get_ip(),
            self.get_port(),
        )
    }
}

#[derive(serde::Deserialize, Clone)]
pub struct EndpointIP {
    ip: String,
}

impl EndpointIP {
    const DEFAULT_IP: &str = "0.0.0.0";

    pub fn new(ip: &str) -> Option<Self> {
        let re = Regex::new(REGEX_IP_ADDRESS).expect("hard-coded str should be valid");

        if re.is_match(ip).is_ok() {
            Some(EndpointIP {
                ip: ip.to_string().clone(),
            })
        } else {
            None
        }
    }

    pub fn get(&self) -> &String {
        &self.ip
    }

    pub(crate) fn parse_ip_from_config(config: &JsonValue) -> Result<EndpointIP, errors::Error> {
        let ip = &config["listener_port"];

        EndpointIP::try_from(ip)
    }
}

impl TryFrom<&JsonValue> for EndpointIP {
    type Error = errors::Error;
    fn try_from(url: &JsonValue) -> Result<Self, Self::Error> {
        if url.is_string().not() {
            error!(
                "Missing URL address in wesad.conf. Using default {}",
                EndpointIP::DEFAULT_IP
            );
        }

        let url = url.to_string();

        EndpointIP::new(&url).ok_or(errors::Error::EndpointErr(
            "Could not parse ip from wesad.conf".to_string(),
        ))
    }
}

impl Default for EndpointIP {
    fn default() -> Self {
        Self {
            ip: EndpointIP::DEFAULT_IP.to_string(),
        }
    }
}

#[derive(serde::Deserialize, Copy, Clone)]
pub struct EndpointPort {
    port: u16,
}

impl EndpointPort {
    const DEFAULT_PORT: u16 = 22000;

    pub fn new(port: u16) -> Self {
        Self { port }
    }

    pub(crate) fn parse_port_from_config(
        config: &JsonValue,
    ) -> Result<EndpointPort, errors::Error> {
        let port = &config["listener_port"];

        if port.is_number().not() {
            error!(
                "Port {port} provided in wesad.conf is not valid. Please select\
                between 1-65535. Using default..."
            );
        }

        if let Some(port_u16) = port.as_u16() {
            Ok(Self { port: port_u16 })
        } else {
            error!(
                "Could not parse port '{port}'. Please ensure you use a number 1-65535.\
                    Reverting to default {}.",
                EndpointPort::DEFAULT_PORT
            );
            Err(EndpointErr(format!(
                "Could not parse port '{port}'. Please ensure you use\
                a number 1-65535."
            )))
        }
    }

    pub fn get(&self) -> &u16 {
        &self.port
    }
}

impl Default for EndpointPort {
    fn default() -> Self {
        Self {
            port: EndpointPort::DEFAULT_PORT,
        }
    }
}

#[derive(Clone)]
pub struct ProgramPaths {
    log: PathBuf,
    persist: PathBuf,
    etc: PathBuf,
}

impl ProgramPaths {
    // Initializes the paths for the program files based on whether this executable
    // is running from a dev build folder or on a real machine.
    pub fn build_paths() -> Self {
        ProgramPaths::init_env_directories()
            .unwrap_or_else(|e| panic!("Could not initialize directories: {e}"))
    }

    pub fn get_log(self: &ProgramPaths) -> &PathBuf {
        &self.log
    }

    pub fn get_etc(self: &ProgramPaths) -> &PathBuf {
        &self.etc
    }

    pub fn get_persist(self: &ProgramPaths) -> &PathBuf {
        &self.persist
    }

    fn init_env_directories() -> Result<Self, errors::Error> {
        let dirs = directories::ProjectDirs::from("com", "beepdodev", "wesad")
            .expect("Failed to build ProjectDirs directories");

        let etc = dirs.config_dir().to_path_buf();
        let log = dirs.state_dir().unwrap().to_path_buf();
        let persist = dirs.data_dir().to_path_buf();

        std::fs::create_dir_all(etc.join("webhooks.d"))?;
        info!(
            "Config directory: {}",
            etc.to_str()
                .expect("Should have panicked above if this was not usable.")
        );

        std::fs::create_dir_all(&log)?;
        info!(
            "Logs directory: {}",
            log.to_str()
                .expect("Should have panicked above if this was not usable.")
        );

        std::fs::create_dir_all(&persist)?;

        match std::fs::File::create_new(etc.join("wesad.status")) {
            Ok(mut file) => {
                info!(
                    "Generated new wesad.status in {}",
                    etc.clone().into_string().unwrap()
                );
                let _ = file.write(config_defaults_as_bytes());
            }
            Err(_) => info!(
                "Found wesad.status at {}",
                etc.clone().into_string().unwrap()
            ),
        }

        Ok(Self { log, persist, etc })
    }
}

fn config_defaults_as_bytes() -> &'static [u8] {
    r#"{
    "ip":"0.0.0.0",
    "port":22000
    }
    "#
    .as_bytes()
}

pub(super) fn open_as_string(path: &str, name: &str, ext: &str) -> Result<String, errors::Error> {
    // Combine the path and name into a single PathBuf
    let path_full: &PathBuf = &PathBuf::from(path).join(format!("{}{}", name, ext));

    // Open the config file and prep a string buffer to receive it's contents
    let mut file = File::open(path_full)?;
    let mut str_buf: String = String::new();

    // Write the contents of the conf file to the string buffer and
    // parse it to a json object
    file.read_to_string(&mut str_buf)?;
    Ok(str_buf)
}

fn parser_status_tags(path: &str, name: &str) -> Result<Vec<String>, errors::Error> {
    let mut tags = Vec::new();

    // Open the json template embed file
    let json_str: &String = &open_as_string(path, name, ".tags")?;

    let re = Regex::new(REGEX_TAGS)?;
    let matches = re.captures_iter(json_str);

    for regmatch in matches {
        tags.push(regmatch.unwrap().get(2).unwrap().as_str().to_string());
    }

    Ok(tags)
}

pub(crate) fn webhooks_parse_all_configs(
    service: &service::ServiceInner,
) -> Result<(), errors::Error> {
    debug!("Starting webhook parse:");
    // Get iterator of all available config files
    let webhook_paths = parser_get_config_list(service.get_paths().get_etc())?;

    // Prep regex object for capturing names & extensions of config files
    let re = Regex::new(io::REGEX_CONF)?;

    for webhook_path in webhook_paths {
        let path_string = match webhook_path.into_string() {
            Ok(s) => s,
            Err(buf) => {
                warn!("Failed to parse PathBuf to String: {}", buf.display());
                continue;
            }
        };

        let captures = re.captures(&path_string)?;

        if captures.is_none() {
            continue;
        }

        debug!("Config captures: {}", captures.iter().len());

        let (file_path, file_name, file_ext) = parser_extract_regex_captures(&captures);

        // Match on the third capture group, the extension
        let result = match file_ext.as_str() {
            ".alert" => parser_alert_config(service, &file_path, &file_name),
            ".status" => parser_status_config(service, &file_path, &file_name),
            _ => unreachable!("Regex capture should only allow above options"),
        };

        if let Err(e) = result {
            warn!("Failed to parse {file_name}{file_ext}: {e}");
        }
    }
    debug!("Parsing finished");
    Ok(())
}

fn parser_get_config_list(path: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
    // Get iterator of all available config files
    let webhooks_dir = &path.join(io::ETC_PATH_WEBHOOKS);
    debug!(
        "Webhooks directory to scan: {}",
        webhooks_dir.to_str().unwrap()
    );

    // read_dir iterator contains ReadDir objects
    read_dir(webhooks_dir).map(|dir| {
        // each ReadDir object has entries for contained objects
        dir.map(|entry| {
            entry.unwrap().path() // convert entry to PathBuf
        })
        .collect::<Vec<PathBuf>>() // collect PathBufs to a Vec
    })
}

fn parser_extract_regex_captures(captures: &Option<Captures<String>>) -> (String, String, String) {
    let path: String = captures
        .as_ref()
        .expect("None should not be possible after .is_none() check")
        .get(1)
        .expect("Regex pattern had three requried match groups")
        .as_str()
        .to_string();

    let name: String = captures
        .as_ref()
        .expect("None should not be possible after .is_none() check")
        .get(2)
        .expect("Regex pattern had three requried match groups")
        .as_str()
        .to_string();

    let ext: String = captures
        .as_ref()
        .expect("None should not be possible after .is_none() check")
        .get(3)
        .expect("Regex pattern had three requried match groups")
        .as_str()
        .to_string();

    (path, name, ext)
}

fn parser_alert_config(
    service: &service::ServiceInner,
    path: &str,
    name: &str,
) -> Result<(), errors::Error> {
    let conf_str: &String = &open_as_string(path, name, ".alert")?;
    let conf_json = json::parse(conf_str)?;

    let alert = webhook::AlertDescriptor::new(
        name.to_string(),
        conf_json["url"].to_string(),
        path.to_string(),
    );

    alert.write_to_webhooks_table(&service.wait_lock())
}

fn parser_status_config(
    service: &service::ServiceInner,
    path: &str,
    name: &str,
) -> Result<(), errors::Error> {
    let conf_str: &String = &open_as_string(path, name, ".status")?;
    let conf_json = json::parse(conf_str)?;

    parser_validate_status_config(&conf_json, name)?;

    // Check if a message_id was provided in the config
    let msg_id = if conf_json["msg_id"].is_null() {
        None
    } else {
        Some(conf_json["msg_id"].to_string())
    };

    let period = webhook::Period::from_type_value(
        &conf_json["interval"].to_string(),
        conf_json["period"].as_i64().unwrap(),
    )
    .ok_or(errors::Error::ClientErr(
        "Provided period was incorrectly formatted".to_string(),
    ))?;

    let status = webhook::StatusDescriptor::new(
        conf_json["webhook"].to_string(),
        conf_json["url"].to_string(),
        path.to_string(),
        period,
        None,
        msg_id,
    );

    // Find all the tags in the associated .tags file
    let tags = parser_status_tags(path, name)?;

    // Write the webhooks and tags to the respective tables
    status.write_to_webhooks_table(&service.wait_lock())?;
    status.write_to_tags_table(&tags, &service.wait_lock())?;

    Ok(())
}

fn parser_validate_status_config(json_data: &JsonValue, name: &str) -> Result<(), errors::Error> {
    if json_data["webhook"].to_string().as_str() != name {
        return Err(ConfigErr(format!(
            "Could not parse {}.status - File name {} does not match webhook name {name}",
            name,
            json_data["webhook"].to_string().as_str()
        )));
    }

    if json_data["url"].is_string() {
    } else {
        ConfigErr(format!("{}.status: invalid webhook url.", name));
    }

    if json_data["type"].is_string() {
    } else {
        ConfigErr(format!(
            "{}.status: invalid webhook type. Choose \"status\" or \"alert\".",
            name
        ));
    }

    if let Ok(webhook::WebhookType::Alert) =
        webhook::WebhookType::from_str(&json_data["type"].to_string())
    {
        return Ok(()); // Other checks are status-specific
    } else {
        ConfigErr(format!(
            "{}.status: invalid webhook type. Choose \"status\" or \"alert\".",
            name
        ));
    }

    if json_data["interval"].is_string() {
    } else {
        ConfigErr(format!(
            "{}.status: invalid webhook interval type. Choose 'seconds', \
            'minutes', or 'hours'.",
            name
        ));
    }

    if json_data["period"].is_number() {
    } else {
        ConfigErr(format!(
            "{}.status: invalid webhook interval value. Choose an integer.",
            name
        ));
    }

    Ok(())
}
