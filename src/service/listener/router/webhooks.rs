use super::*;

pub(super) fn router(service: Arc<Service>) -> axum::Router<Arc<Service>> {
    let router = axum::Router::new().with_state(Arc::clone(&service));

    router
}
