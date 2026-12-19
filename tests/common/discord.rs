use axum::{
    extract::{Json, Path, Query, State},
    http::StatusCode,
    routing::{get, patch, post},
};
use json;
use serde::{self, Deserialize};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

#[derive(Clone, PartialEq)]
pub enum ResponseType {
    Malformed,
    Success,
}

#[derive(Deserialize)]
struct Uri {
    wait: String,
    with_components: String,
}

impl std::fmt::Display for Uri {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "           wait: {}", self.wait).unwrap();
        writeln!(f, "with_components: {}", self.with_components).unwrap();
        Ok(())
    }
}

pub fn run_mock_discord_api(response_type: ResponseType) -> (u16, Receiver<u16>) {
    let (tx, rx) = std::sync::mpsc::channel();

    std::thread::spawn(move || {
        run_listener(tx, response_type);
    });

    // Block on the webserver returning the port assigned by the OS
    let port = rx.recv().unwrap();

    (port, rx)
}

fn run_listener(tx_port: Sender<u16>, response_type: ResponseType) {
    // This run_listener function is running within a spawned thread

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Failed to build listener runtime");

    // Provided by the test case to tell the mock server to simulate certain responses
    // so that my service can properly handle them
    let response_type = Arc::new(response_type);

    rt.block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let router = axum::Router::new()
            .route("/webhooks/{id}/{token}", post(post_webhook))
            .with_state(Arc::clone(&response_type))
            .route(
                "/webhooks/{id}/{token}/messages/{message_id}",
                patch(patch_webhook),
            )
            .with_state(Arc::clone(&response_type))
            .route(
                "/webhooks/{id}/{token}/messages/{message_id}",
                get(get_msg_webhook),
            )
            .with_state(Arc::clone(&response_type));

        // Retrieve the port and send it back so the main service knows where to point
        // the HTTP requests
        let port = listener.local_addr().unwrap().port();

        tx_port.send(port).expect("MPSC should be able to receive");

        println!("Mock server starting on port {port}"); // This is firing
        // Run the webserver
        if let Err(e) = axum::serve(listener, router).await {
            panic!("Discord mock API failed with error {e}") // This is not printing
        }
    });
}

async fn post_webhook(
    State(response_type): State<Arc<ResponseType>>,
    Path((id, token)): Path<(String, String)>,
    Query(query): Query<Uri>,
    // Json(payload): json::JsonValue,
) -> axum::response::Response {
    println!("Post received {}/{}", id, token);
    println!("Query: {query}");

    if id != "rick" || token != "astley" {
        return post_webhook_not_found().await;
    }

    if *response_type == ResponseType::Malformed {
        return post_webhook_malformed().await;
    };

    if query.wait == "true" {
        return post_webhook_wait().await;
    };

    post_webhook_nowait().await
}

async fn patch_webhook(
    State(response_type): State<Arc<ResponseType>>,
    Path((id, token, message_id)): Path<(String, String, String)>,
    Query(query): Query<Uri>,
    // Json(payload): json::JsonValue,
) -> axum::response::Response {
    println!("Post received {}/{}", id, token);
    println!("Query: {query}");

    if id != "rick" || token != "astley" || message_id != "123456789" {
        return post_webhook_not_found().await;
    }

    if *response_type == ResponseType::Malformed {
        return post_webhook_malformed().await;
    };

    if query.wait == "true" {
        return post_webhook_wait().await;
    };

    post_webhook_nowait().await
}

async fn post_webhook_wait() -> axum::response::Response {
    let body = json::object! {
        "id": 123456789
    };

    dbg!("Responding with body {}", &body["id"]);

    axum::response::Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "application/json")
        .body(body.dump().into())
        .unwrap()
}

async fn post_webhook_malformed() -> axum::response::Response {
    println!("Sending malformed response");
    axum::response::Response::builder()
        .status(StatusCode::NOT_ACCEPTABLE)
        .header("Content-Type", "application/json")
        .body(().into())
        .unwrap()
}

async fn post_webhook_not_found() -> axum::response::Response {
    println!("Sending not found response");

    axum::response::Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header("Content-Type", "application/json")
        .body(().into())
        .unwrap()
}

async fn post_webhook_nowait() -> axum::response::Response {
    println!("Sending nowait response");
    axum::response::Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "application/json")
        .body(().into())
        .unwrap()
}

async fn get_msg_webhook(Path(message_id): Path<String>) -> axum::response::Response {
    println!("HIT get_msg_webhook");

    if message_id == "123456789" {
        return axum::response::Response::builder()
            .status(StatusCode::OK)
            .body(json::object! {"id" : "123456789"}.dump().into())
            .unwrap();
    }

    axum::response::Response::builder()
        .status(StatusCode::NOT_FOUND)
        .body(().into())
        .unwrap()
}
