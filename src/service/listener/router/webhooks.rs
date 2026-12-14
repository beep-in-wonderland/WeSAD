use super::*;

pub(super) fn router(service: Arc<Service>) -> axum::Router<Arc<Service>> {
    axum::Router::new().with_state(Arc::clone(&service))
}
