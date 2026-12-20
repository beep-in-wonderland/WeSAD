use super::*;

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

        // Default message_id value is "0"
        if msg != "0" {
            return msg;
        }

        // Manually drop the guard before sleeping
        drop(statement);
        drop(guard);

        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
    }
}

pub fn insert_test_webhook(session: &Arc<wesad::service::ServiceInner>, port: &u16) {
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

    // Acquire the lock on the shared db connection
    let guard = session.wait_lock();
    let connection = guard.get_connection();

    let mut statement = connection.prepare(query).unwrap();
    statement.next().unwrap();
}
