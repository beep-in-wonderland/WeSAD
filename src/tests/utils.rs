use super::*;

pub struct TestServer {
    inner: Arc<crate::service::ServiceInner>,
    handle: JoinHandle<()>,
}

impl TestServer {
    pub fn get_inner(&self) -> &Arc<crate::service::ServiceInner> {
        &self.inner
    }

    pub fn get_handle(&self) -> &JoinHandle<()> {
        &self.handle
    }
}

pub fn start_wesad_with_test_db(logging: Option<crate::logging::Level>) -> TestServer {
    let mut service = crate::service::ServiceBuilder::new()
        .with_endpoint_ip(&crate::EndpointIP::new("127.0.0.1").expect("Valid IP"))
        .with_endpoint_port(&crate::EndpointPort::new(0))
        .with_logging_level(logging)
        .with_testing_db()
        .build()
        .expect("Known clean inputs");
    let inner = Arc::clone(service.get_inner());

    let handle = std::thread::spawn(move || {
        service.run().expect("WeSAD instance failed unexpectedly");
    });

    // Allow some time for the server to spin up before testing routines try and lock
    // the mutexes
    std::thread::sleep(std::time::Duration::from_millis(500));

    TestServer { inner, handle }
}
