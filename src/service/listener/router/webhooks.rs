use super::*;

pub(super) fn router(service: Arc<ServiceInner>) -> axum::Router<Arc<ServiceInner>> {
    axum::Router::new().with_state(Arc::clone(&service))
}
