pub mod database;
pub mod discord;
pub mod timeouts;

use std::sync::Arc;
use std::thread::JoinHandle;

pub struct TestServer {
    inner: Arc<wesad::service::ServiceInner>,
    handle: JoinHandle<()>,
}

impl TestServer {
    pub fn get_inner(&self) -> &Arc<wesad::service::ServiceInner> {
        &self.inner
    }

    pub fn get_handle(&self) -> &JoinHandle<()> {
        &self.handle
    }
}

/// Builds a new wesad service bound to `localhost` with a random OS-assigned port.
/// Uses a fresh in-memory database and skips reading from persistent config files.
///
/// The assigned port is stored inside the wesad instance, which can be retrieved
/// from the TestServer struct returned by this function:
/// `TestServer.inner.endpoint.get_port()`
///
/// Automatically builds an in-memory database using the wesad schema functions.\
/// Logging is optional due to the service logger not support simultaneous instances.\
/// If you require logging for a particular test, change the call of that test to the\
/// desired logging level and then run the test individually.
pub fn start_wesad_with_test_db(logging: Option<wesad::logging::Level>) -> TestServer {
    let mut service = wesad::service::ServiceBuilder::new()
        .with_endpoint_ip(&wesad::EndpointIP::new("127.0.0.1").expect("Valid IP"))
        .with_endpoint_port(&wesad::EndpointPort::new(0))
        .with_logging_level(logging)
        .with_testing_db()
        .build()
        .expect("Known clean config");
    let inner = Arc::clone(service.get_inner());

    let handle = std::thread::spawn(move || {
        service.run().expect("WeSAD instance failed unexpectedly");
    });

    TestServer { inner, handle }
}
