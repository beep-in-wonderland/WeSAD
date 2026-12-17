use super::*;

pub(super) fn router(service: Arc<ServiceInner>) -> axum::Router<Arc<ServiceInner>> {
    axum::Router::new()
        .route("/health", get(get_health))
        .with_state(Arc::clone(&service))
        .route("/reload", post(post_reload))
}

async fn post_reload(State(service): State<Arc<ServiceInner>>) -> StatusCode {
    info!("Config reload requested. Processing...");

    if let Err(e) = service.reload_configs() {
        error!("Error reloading configs: {e}");
        return StatusCode::INTERNAL_SERVER_ERROR;
    }

    StatusCode::OK
}

async fn get_health(State(service): State<Arc<ServiceInner>>) -> StatusCode {
    let mut buf = String::new();
    buf.push_str("Health check received - ");

    let _guard = service.wait_lock();
    buf.push_str("Mutex OK.");
    info!("{buf}");

    StatusCode::OK
}
