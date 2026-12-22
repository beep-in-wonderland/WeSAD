use super::*;

use axum::{
    extract::{Json, Path, State},
    http::StatusCode,
    routing::{delete, get, post},
};

// mod api;
mod alerts;
mod tags;
mod util;
mod webhooks;

pub(super) fn new(service: Arc<ServiceInner>) -> axum::Router<Arc<ServiceInner>> {
    axum::Router::new()
        // Nest the following api endpoints into their own locations
        .nest("/webhooks", webhooks::router(Arc::clone(&service)))
        .nest("/tags", tags::router(Arc::clone(&service)))
        .nest("/alerts", alerts::router(Arc::clone(&service)))
        .nest("/util", util::router(Arc::clone(&service)))
}
