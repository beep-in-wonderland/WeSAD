use super::*;

pub(super) fn router(service: Arc<Service>) -> axum::Router<Arc<Service>> {
    let router = axum::Router::new()
        .route("/health", get(get_health))
        .with_state(Arc::clone(&service));

    router
}

async fn get_health(State(service): State<Arc<service::Service>>) -> StatusCode {
    let mut buf = String::new();
    buf.push_str("Health check received - ");

    let _guard = service.wait_lock();
    buf.push_str("Mutex OK.");
    info!("{buf}");

    StatusCode::OK
}
