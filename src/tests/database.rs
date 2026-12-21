use super::*;
use wesad::database::*;

pub async fn check_for_new_msg_id(session: &Arc<wesad::service::ServiceInner>) -> Option<String> {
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

        let Ok(sqlite::State::Row) = statement.next() else {
            continue;
        };

        let msg = statement
            .read::<String, usize>(0)
            .expect("Row is available and always parsable to a String");

        // Default message_id value is "0"
        if msg != "0" {
            return Some(msg);
        }

        // Manually drop the guard before sleeping
        drop(statement);
        drop(guard);

        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
    }
}

pub async fn check_for_tag_value(
    session: &Arc<wesad::service::ServiceInner>,
    webhook: &str,
    tag: &str,
) -> Option<String> {
    let query = format!(
        "
        SELECT
            {COL_WEBHOOK_TAG_VALUE}
        FROM
            {TAB_TAGS}
        WHERE
            {COL_WEBHOOK_NAME} = '{webhook}'
        AND
            {COL_WEBHOOK_TAG} = '{tag}'
        "
    );

    loop {
        // At the start of the loop instead of the end to both give time for the
        // test scenario to populate the db, and, to simplify breaking logic
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        let guard = session.wait_lock();
        let connection = guard.get_connection();

        let mut statement = connection.prepare(&query).unwrap();
        let state = statement.next();

        let Ok(sqlite::State::Row) = state else {
            continue;
        };

        println!("Row found");

        let msg = statement
            .read::<String, usize>(0)
            .expect("Know row is readable, all sqlite data can be parsed as a String");

        // Default message_id value is "0"
        if msg != "0" {
            return Some(msg);
        }

        // Manually drop the guard before sleeping
        drop(statement);
        drop(guard);
    }
}

/// Inserts the following test data into the provided WeSAD webhooks table.
/// Uses a localhost url with the user provided `port`, meant to be paired
/// with the mock Discord server.
///
/// Webhook: `astley`
/// Url: `http://127.0.0.1:{port}/webhooks/rick/astley`
/// Type: `status`
/// Path: `:test:`
/// Period: `1000`
/// Last, MessageID: `0`
pub fn insert_test_webhook_with_mock_url(session: &Arc<wesad::service::ServiceInner>, port: &u16) {
    let webhook_url = format!("http://127.0.0.1:{}/webhooks/rick/astley", port);
    println!("{webhook_url}");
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

/// Inserts the following test data into the provided WeSAD webhooks table
/// Webhook: `astley`
/// Url: `:test:`
/// Type: `status`
/// Path: `:test:`
/// Period: `1000`
/// Last, MessageID: `0`
pub fn insert_test_webhook_no_url(session: &Arc<wesad::service::ServiceInner>) {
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
            VALUES ('astley', ':test:', 'status', ':test:', 1000, 0, 0, 0)"
    );

    // Acquire the lock on the shared db connection
    let guard = session.wait_lock();
    let connection = guard.get_connection();

    let mut statement = connection.prepare(query).unwrap();
    statement.next().unwrap();
}

/// Inserts the following test data into the provided WeSAD ServiceInner:
///   Webhook: `astley`
///       Tag: `never`
///     Value: `0`
pub fn insert_test_tags(session: &Arc<wesad::service::ServiceInner>) {
    let query = format!(
        "
    INSERT INTO {TAB_TAGS}
    (
        {COL_WEBHOOK_NAME},
        {COL_WEBHOOK_TAG},
        {COL_WEBHOOK_TAG_VALUE},
        {COL_ORPHANED}
    )
    VALUES
        ('astley', 'never', '0', 0)
    "
    );

    let guard = session.wait_lock();
    let connection = guard.get_connection();
    let mut statement = connection.prepare(query).unwrap();
    statement.next().unwrap();
}
