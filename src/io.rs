use super::*;

use crate::File;
use crate::Write;
use crate::json::{self, JsonValue, object};
use crate::logging::*;

use crate::errors::Error::*;
use crate::fancy_regex::{
    Regex,
    Captures,
};
use crate::webhook::WriteToWebhooks;
use crate::webhook::WriteToTags;

pub const ETC_PATH_DEV: &str = "dev/etc/";
pub const LOG_PATH_DEV: &str = "dev/log/";
pub const DATA_PATH_DEV: &str = "dev/lib/";
pub const ETC_PATH_WEBHOOKS: &str = "webhooks.d";

pub const DEFAULT_ADDR: &str = "0.0.0.0";
pub const DEFAULT_PORT: &str = "22000";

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

#[derive(Clone)]
pub(super) struct RuntimeConfig {
    pub(super) listener_addr: String,
    pub(super) listener_port: String,
    pub(super) smtp_user: String,
    pub(super) smtp_target: String,
    pub(super) smtp_host: String,
    pub(super) smtp_port: String,
}

impl RuntimeConfig {
    pub(super) fn new(paths: &io::ProgramPaths) -> Self {
        let json_str = io::open_as_string(
            &paths.get_etc().to_str().unwrap().to_string(),
            &"wesad".to_string(),
            &".status".to_string(),
        )
        .unwrap_or(
            // If the file wasn't found, generate an empty json str so defaults get populated
            "{\"never gonna\" : \"give you up\"}".to_string(),
        );

        let config =
            json::parse(json_str.as_str()).expect("Either config was found or blank was generated");

        let result = RuntimeConfig {
            listener_addr: RuntimeConfig::has_key_or_default(&config, vec!["listener_addr"]),
            listener_port: RuntimeConfig::has_key_or_default(&config, vec!["listener_port"]),
            smtp_user: RuntimeConfig::has_key_or_default(&config, vec!["smtp_config", "smtp_user"]),
            smtp_target: RuntimeConfig::has_key_or_default(
                &config,
                vec!["smtp_config", "smtp_target"],
            ),
            smtp_host: RuntimeConfig::has_key_or_default(&config, vec!["smtp_config", "smtp_host"]),
            smtp_port: RuntimeConfig::has_key_or_default(&config, vec!["smtp_config", "smtp_port"]),
        };

        debug!("{}", result);
        result
    }

    fn has_key_or_default(jsonval: &JsonValue, keys: Vec<&str>) -> String {
        let mut target: JsonValue = jsonval.clone();

        for key in keys {
            if target.has_key(key) {
                target = target[key].clone();
            } else {
                return match key {
                    "listener_addr" => DEFAULT_ADDR,
                    "listener_port" => DEFAULT_PORT,
                    _ => "",
                }
                .to_string();
            }
        }
        return target.to_string();
    }
}

impl Display for RuntimeConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "RuntimeConfig:
        listener-ip: {}:{}
        smtp user: {}
        smtp target: {}
        smtp host: {}:{}",
            self.listener_addr,
            self.listener_port,
            self.smtp_user,
            self.smtp_target,
            self.smtp_host,
            self.smtp_port
        )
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

        std::fs::create_dir_all(&etc.join("webhooks.d"))?;
        info!(
            "Config directory: {}",
            &etc.to_str()
                .expect("Should have panicked above if this was not usable.")
        );

        std::fs::create_dir_all(&log)?;
        info!(
            "Logs directory: {}",
            &log.to_str()
                .expect("Should have panicked above if this was not usable.")
        );

        std::fs::create_dir_all(&persist)?;

        match std::fs::File::create_new(&etc.join("wesad.status")) {
            Ok(mut file) => {
                info!(
                    "Generated new wesad.status in {}",
                    &etc.clone().into_string().unwrap()
                );
                let _ = file.write(config_defaults_as_str().as_bytes());
            }
            Err(_) => info!(
                "Found wesad.status at {}",
                &etc.clone().into_string().unwrap()
            ),
        }

        Ok(Self { log, persist, etc })
    }
}

pub(super) fn open_as_string(
    path: &String,
    name: &String,
    ext: &str,
) -> Result<String, errors::Error> {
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

fn parser_status_tags(
    path: &String,
    name: &String,
) -> Result<Vec<String>, errors::Error> {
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

fn config_defaults_as_str() -> String {
    let config = object! {
        listener_addr : DEFAULT_ADDR,
        listener_port : DEFAULT_PORT,
    };

    config.pretty(4)
}

pub(crate) fn webhooks_parse_all_configs(
    service: &service::Service,
) -> Result<(), errors::Error> {

    debug!("Starting webhook parse:");

    // Get iterator of all available config files
    let webhook_paths = parser_get_config_list(&service.get_paths().get_etc())?;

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
            continue
        }

        let (file_path, file_name, file_ext) = 
            parser_extract_regex_captures(&captures);
        
        // Match on the third capture group, the extension
        match file_ext.as_str() {
            ".alert" => parser_alert_config(&service, &file_path, &file_name),
            ".status" => parser_status_config(&service, &file_path, &file_name),
            _ => unreachable!("Regex capture should only allow above options")
        }?;
        
    }

    Ok(())
}

fn parser_get_config_list(path: &PathBuf) 
-> Result<Vec<PathBuf>, std::io::Error> {
    // Get iterator of all available config files
    let webhooks_dir = &path.join(io::ETC_PATH_WEBHOOKS);
    
    // read_dir iterator contains ReadDir objects
    read_dir(webhooks_dir).map(|dir| {
        // each ReadDir object has entries for contained objects
        dir.map(|entry|{
            entry.unwrap().path() // convert entry to PathBuf
        }).collect::<Vec<PathBuf>>() // collect PathBufs to a Vec
    })
}

fn parser_extract_regex_captures(captures: &Option<Captures<String>>) 
-> (String, String, String) {

    let path: String = captures.as_ref()
        .expect("None should not be possible after .is_none() check")
        .get(1).expect("Regex pattern had three requried match groups")
        .as_str().to_string();
    
    let name: String = captures.as_ref()
        .expect("None should not be possible after .is_none() check")
        .get(2).expect("Regex pattern had three requried match groups")
        .as_str().to_string();

    let ext: String = captures.as_ref()
        .expect("None should not be possible after .is_none() check")
        .get(3).expect("Regex pattern had three requried match groups")
        .as_str().to_string();

    (path, name, ext)
}

fn parser_alert_config(service: &service::Service, path: &String, name: &String)
-> Result<(), errors::Error> {

    let conf_str: &String = &open_as_string(path, name, ".alert")?;

    let conf_json = json::parse(conf_str)?;
    
    parser_validate_config(&conf_json, &name)?;
    
    let alert = webhook::AlertDescriptor {
        name: name.clone(),
        url: conf_json["url"].to_string(),
        path: path.clone(),
    };

    alert.write_to_webhooks_table(&service.wait_lock())
}

fn parser_status_config(
service: &service::Service, path: &String, name: &String
)-> Result<(), errors::Error> {

    let conf_str: &String = &open_as_string(&path, &name, ".status")?;
    let conf_json = json::parse(conf_str)?;
    
    parser_validate_config(&conf_json, &name)?;

    // Check if a message_id was provided in the config
    let msg_id = if conf_json["msg_id"].is_null() {
        None
    } else {
        Some(conf_json["msg_id"].to_string())
    };

    let period = webhook::Period::from_type_value(
        &conf_json["interval"].to_string(), 
        conf_json["period"].as_i64().unwrap());
    
    let status = webhook::StatusDescriptor {
        name: name.clone(),
        url: conf_json["url"].to_string(),
        path: path.clone(),
        period,
        last: None,
        msg_id,
    };

    // Find all the tags in the associated .tags file
    let tags = parser_status_tags(&path, &name)?;
    
    status.write_to_webhooks_table(&service.wait_lock())?;
    status.write_to_tags_table(&tags, &service.wait_lock())?;
    
    Ok(())
}


fn parser_validate_config(
    json_data: &JsonValue, name: &String
) -> Result<(), errors::Error> {
    if json_data["url"].is_string() {
    } else {
        ConfigErr(format!("{}.status: invalid webhook url.", &name));
    }

    if json_data["type"].is_string() {
    } else {
        ConfigErr(format!(
            "{}.status: invalid webhook type. Choose \"status\" or \"alert\".",
            &name
        ));
    }

    if let Ok(webhook::WebhookType::Alert) = 
        webhook::WebhookType::from_str(&json_data["type"].to_string()) {

            return Ok(()) // Other checks are status-specific

    } else {
        ConfigErr(format!(
            "{}.status: invalid webhook type. Choose \"status\" or \"alert\".",
            &name
        ));
    }
        

    if json_data["interval"].is_string() {
    } else {
        ConfigErr(format!(
            "{}.status: invalid webhook interval type. Choose 'seconds', \
            'minutes', or 'hours'.",
            &name
        ));
    }

    if json_data["period"].is_number() {
    } else {
        ConfigErr(format!(
            "{}.status: invalid webhook interval value. Choose an integer.",
            &name
        ));
    }

    Ok(())
}

