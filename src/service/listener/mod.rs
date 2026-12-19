use super::*;

use crate::Display;
use crate::serde::Deserialize;

pub(crate) mod router;

// TODO Implement a "key" for API updates so that webhook name is not enough
// to override database entries

#[derive(Deserialize)]
pub(crate) struct StatusUpdate {
    webhook: String,
    content: Vec<TagValue>,
}

impl StatusUpdate {
    pub(crate) fn get_webhook(&self) -> &String {
        &self.webhook
    }

    pub(crate) fn get_content(&self) -> &Vec<TagValue> {
        &self.content
    }
}

#[derive(Deserialize)]
struct AlertUpdate {
    webhook: String,
    content: String,
}

impl Display for StatusUpdate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut values_str: String = String::from("\n");

        for pl in &self.content {
            values_str.push_str(format!("{} : \"{}\"", pl.tag, pl.value).as_str());
        }

        write!(
            f,
            "StatusUpdate:
        webhook: {}
        values:{}",
            self.webhook, values_str
        )
    }
}

#[derive(Deserialize)]
pub struct TagValue {
    pub tag: String,
    pub value: String,
}

impl TagValue {
    pub fn new<T>(tag: T, value: T) -> Self
    where
        T: Display + Clone,
    {
        TagValue {
            tag: tag.to_string().clone(),
            value: value.to_string().clone(),
        }
    }
}

pub(super) fn run(
    service: Arc<ServiceInner>,
) -> Result<ThreadHandle<Result<(), errors::Error>>, errors::Error> {
    Ok(ThreadHandle::Listener(thread::spawn(move || {
        build_webserver(service)
    })))
}

fn build_webserver(service: Arc<ServiceInner>) -> Result<(), errors::Error> {
    // Start a tokio runtime on a single thread
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Failed to build listener runtime");

    // Make the axum router

    let endpoint = service
        .endpoint
        .lock()
        .expect("TODO clean this later")
        .get();

    loop {
        // Continuously try and listen on the provided address.
        rt.block_on(async {
            let listener = tokio::net::TcpListener::bind(&endpoint).await.unwrap();
            let router = router::new(Arc::clone(&service)).with_state(Arc::clone(&service));

            // The following code is required for testing servers where port 0 is supplied to
            // listener and the OS decides a port at runtime.
            let port = listener.local_addr().unwrap().port();
            service
                .endpoint
                .lock()
                .expect("TODO clean this up later")
                .set_ip(port);

            debug!(
                "Running wesad listener on {}",
                service.endpoint.lock().unwrap().get()
            );
            // Run the webserver
            if let Err(e) = axum::serve(listener, router).await {
                warn!("Axum webserver failed with error {e}")
            }
        });

        // Only try and restart once per second.
        thread::sleep(std::time::Duration::from_secs(1));

        // TODO implement a dynamic error counter to decide when "too many recent errors"
        // means that the program should abort.
    }
}
