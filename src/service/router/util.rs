use super::*;

pub(super) fn router(service: Arc<Service>) -> axum::Router<Arc<Service>> {
    let router = axum::Router::new();

    router
}
