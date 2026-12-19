pub mod discord;

use std::sync::Arc;
use std::thread::JoinHandle;

// DATABASE CONSTANTS -- MAKE SURE THESE STAY UP TO DATE
pub const TAB_WEBHOOKS: &str = "webhooks";
pub const COL_WEBHOOK_NAME: &str = "webhook";
pub const COL_WEBHOOK_URL: &str = "url";
pub const COL_WEBHOOK_TYPE: &str = "webhook_type";
pub const COL_PATH: &str = "path";
pub const COL_PERIOD: &str = "period";
pub const COL_ORPHANED: &str = "orphaned";
pub const COL_MESSAGE_ID: &str = "messageId";
pub const COL_LAST: &str = "last";

pub const TAB_TAGS: &str = "tags";
pub const COL_WEBHOOK_TAG: &str = "tag";
pub const COL_WEBHOOK_TAG_VALUE: &str = "value";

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

/// Builds a new testing server bound to the process-internal 127.0.0.1:0 address.
///
/// Automatically builds an in-memory database using the wesad schema functions.
pub fn start_testing_server(logging: bool) -> TestServer {
    let level = if logging {
        Some(wesad::logging::Level::Debug)
    } else {
        None
    };

    let mut service = wesad::service::ServiceBuilder::new()
        .with_endpoint_ip(&wesad::io::EndpointIP::new("127.0.0.1").expect("Valid IP"))
        .with_endpoint_port(&wesad::io::EndpointPort::new(0))
        .with_logging_level(&level)
        .with_testing_db()
        .build();
    let inner = Arc::clone(service.get_inner());

    let handle = std::thread::spawn(move || {
        service.run().expect("uh oh");
    });

    TestServer { inner, handle }
}

pub fn insert_test_webhook(connection: &sqlite::Connection, port: &u16) {
    let webhook_url = format!("http://127.0.0.1:{port}/webhooks/rick/astley");
    dbg!(&webhook_url);
    let query = format!(
        "
    INSERT INTO {TAB_WEBHOOKS}
        (
            {COL_WEBHOOK_NAME}, 
            {COL_WEBHOOK_URL}, 
            {COL_WEBHOOK_TYPE},
            {COL_PATH}, 
            {COL_PERIOD}, 
            {COL_ORPHANED}, 
            {COL_LAST}, 
            {COL_MESSAGE_ID}
        ) 
            VALUES ('astley', '{webhook_url}', 'status', ':test:', 1000, 0, 0, 0)"
    );

    let mut statement = connection.prepare(query).unwrap();
    statement.next().unwrap();
}

pub async fn check_for_new_msg_id(session: &Arc<wesad::service::ServiceInner>) -> String {
    let query = format!(
        "
        SELECT
            {COL_MESSAGE_ID}
        FROM
            {TAB_WEBHOOKS}
        WHERE
            {COL_WEBHOOK_NAME} = 'astley'
        "
    );

    loop {
        let guard = session.wait_lock();
        let connection = guard.get_connection();

        let mut statement = connection.prepare(&query).unwrap();
        statement.next().unwrap();

        let msg = statement.read::<String, usize>(0).unwrap();

        if msg != "0" {
            return msg;
        }

        // Manually drop borrows so the guard can be released
        drop(statement);
        drop(guard);

        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
    }
}
