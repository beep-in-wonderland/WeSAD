use super::*;

use crate::axum::{
    extract::{Json, State},
    http::StatusCode,
    routing::{get, post},
};
use crate::serde::Deserialize;

mod router;

// TODO Implement a "key" for API updates so that webhook name is not enough
// to override database entries

#[derive(Deserialize)]
pub(crate) struct StatusUpdate {
    webhook: String,
    content: Vec<TagValue>,
}

impl StatusUpdate {
    pub(crate) fn get_webhook(&self) -> &String {
        &self.webhook
    }

    pub(crate) fn get_content(&self) -> &Vec<TagValue> {
        &self.content
    }
}

#[derive(Deserialize)]
struct AlertUpdate {
    webhook: String,
    content: String,
}

impl Display for StatusUpdate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut values_str: String = String::from("\n");

        for pl in &self.content {
            values_str.push_str(format!("{} : \"{}\"", pl.tag, pl.value).as_str());
        }

        write!(
            f,
            "StatusUpdate:
        webhook: {}
        values:{}",
            self.webhook, values_str
        )
    }
}

#[derive(Deserialize)]
pub struct TagValue {
    pub tag: String,
    pub value: String,
}

impl TagValue {
    pub fn new<T>(tag: T, value: T) -> Self
    where
        T: Display + Clone,
    {
        TagValue {
            tag: tag.to_string().clone(),
            value: value.to_string().clone(),
        }
    }
}

pub(super) fn run(
    service: crate::service::Service,
) -> Result<ThreadHandle<Result<(), errors::Error>>, errors::Error> {
    Ok(ThreadHandle::Listener(thread::spawn(move || {
        build_webserver(service)
    })))
}

fn build_webserver(service: crate::service::Service) -> Result<(), errors::Error> {
    // Start a tokio runtime on a single thread
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Failed to build listener runtime");

    // Create an Arc for sharing across endpoints
    let service = Arc::new(service);

    // Make the axum router

    let target_ip = format!(
        "{}:{}",
        service.runtime_config.listener_addr, service.runtime_config.listener_port
    );

    loop {
        // Continuously try and listen on the provided address.
        rt.block_on(async {
            let listener = tokio::net::TcpListener::bind(&target_ip).await.unwrap();
            let router = router::new(Arc::clone(&service)).with_state(Arc::clone(&service));

            if let Err(e) = axum::serve(listener, router).await {
                warn!("Axum webserver failed with error {e}")
            }
        });

        // Only try and restart once per second.
        thread::sleep(std::time::Duration::from_secs(1));

        // TODO implement a dynamic error counter to decide when "too many recent errors"
        // means that the program should abort.
    }
}

async fn build_listener(service: Arc<Service>) -> Result<(), errors::Error> {
    let target_ip = format!(
        "{}:{}",
        service.runtime_config.listener_addr, service.runtime_config.listener_port
    );

    let app: axum::Router = axum::Router::new()
        // POST paths
        //              /reload - Reload `webhooks.d` configs
        .route("/reload", post(post_reload))
        .with_state(Arc::clone(&service))
        //
        .route("/alert", post(post_alert))
        .with_state(Arc::clone(&service))
        // GET paths
        //              /health - Simple health check
        .route("/health", get(get_health))
        .with_state(Arc::clone(&service));

    let listener = tokio::net::TcpListener::bind(target_ip).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

// --------------------------------- Endpoint functions

async fn post_reload(State(service): State<Arc<service::Service>>) -> StatusCode {
    info!("Config reload requested. Processing...");

    if let Err(e) = service.reload_configs() {
        error!("Error reloading configs: {e}");
        return StatusCode::INTERNAL_SERVER_ERROR;
    }

    StatusCode::OK
}

async fn get_health(State(service): State<Arc<service::Service>>) -> StatusCode {
    let mut buf = String::new();
    buf.push_str("Health check received - ");

    let _guard = service.wait_lock();
    buf.push_str("Mutex OK.");
    info!("{buf}");

    StatusCode::OK
}

async fn post_alert(
    State(service): State<Arc<service::Service>>,
    Json(payload): Json<AlertUpdate>,
) -> StatusCode {
    info!(
        "POST alert received to HTTP listener for webhook: {}",
        payload.webhook
    );

    // TODO: Add a "raw" flag that allows the client to specify whether this
    // post should simply put 'content' into a regular Discord text message,
    // or,
    // If the 'content' of the POST is a fully-formatted Discord embed
    //
    // Current implementation is a regular Discord text message.

    let alert = database::read::alert_webhook(&service.wait_lock(), &payload.webhook).unwrap();

    let payload_component = json::object! {
        id: 349329185,
        type: 10,
        content: payload.content.as_str()
    };

    let alert_payload: json::JsonValue = json::object! {
        content: "",
        tts: false,
        flags: 32768,
        embeds: [],
        components: [
            payload_component
        ],
        actions: {}
    };

    if let Err(e) = updater::http_post_new_webhook(&alert, alert_payload.to_string()).await {
        warn!(
            "POST alert failed for webhook {} with error code: {e}",
            payload.webhook
        );
        return StatusCode::INTERNAL_SERVER_ERROR;
    }

    StatusCode::OK
}
