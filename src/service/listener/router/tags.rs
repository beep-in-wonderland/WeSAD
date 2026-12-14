use super::*;

pub(super) fn router(service: Arc<Service>) -> axum::Router<Arc<Service>> {
    let router = axum::Router::new()
        .route("/{webhook}", post(update_tags))
        .with_state(Arc::clone(&service));

    router
}

async fn update_tags(
    State(service): State<Arc<Service>>,
    Path(webhook): Path<String>,
    Json(payload): Json<StatusUpdate>,
) -> StatusCode {
    info!(
        "POST received to HTTP listener for webhook: {}",
        payload.get_webhook()
    );

    if &webhook != payload.get_webhook() {
        error!(
            "API endpoint does not match provided webhook name: \
            \"{}\" vs \"{}\".",
            webhook,
            payload.get_webhook()
        );
        return StatusCode::NOT_ACCEPTABLE;
    };

    let guard = service.wait_lock();

    for pl in payload.get_content() {
        if let Err(e) = database::write::update_webhook_tag(&guard, &webhook, &pl.tag, &pl.value) {
            warn!(
                "Tag {} : \"{}\" failed to update, error {e}",
                pl.tag, pl.value
            )
        } else {
            debug!(
                "Tag value updated successfully: {}: \"{}\"",
                pl.tag, pl.value
            );
        }
    }

    StatusCode::OK
}
