use super::*;

pub struct TestServer {
    pub inner: Arc<wesad::service::ServiceInner>,
    pub handle: JoinHandle<()>,
}
/// Builds a new testing server bound to the process-internal 127.0.0.1:0 address.
///
/// Automatically builds an in-memory database using the wesad schema functions.
pub fn start_testing_server() -> TestServer {
    let mut service = wesad::service::ServiceBuilder::new()
        .with_endpoint_ip(&wesad::io::EndpointIP::new("127.0.0.1").expect("Valid IP"))
        .with_endpoint_port(&wesad::io::EndpointPort::new(0))
        .with_logging_level(&wesad::logging::Level::Warn)
        .with_testing_db()
        .build();

    let inner = std::sync::Arc::clone(service.get_inner());

    let handle = std::thread::spawn(move || {
        service.run().expect("uh oh");
    });

    TestServer { inner, handle }
}
