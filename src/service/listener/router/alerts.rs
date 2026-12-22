use super::*;

pub(super) fn router(service: Arc<ServiceInner>) -> axum::Router<Arc<ServiceInner>> {
    axum::Router::new()
        .with_state(Arc::clone(&service))
        .route("/{webhook}", post(post_alert))
}

async fn post_alert(
    State(service): State<Arc<ServiceInner>>,
    Path(webhook): Path<String>,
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
    // Current implementation is non-raw.
    //
    // ALSO TODO All the database errors need to be handled better instead of unwrap()

    let alert = database::read::alert_descriptor(&service.wait_lock(), &webhook).unwrap();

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
