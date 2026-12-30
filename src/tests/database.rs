use super::*;
use wesad::database::*;

pub async fn check_for_webhook_column_loop(
    service: &Arc<wesad::service::ServiceInner>,
    webhook: &str,
    column: &WebhookColumns,
    target: &str,
) -> Option<String> {
    loop {
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        if let Some(result) = read::webhook_column(
            &service.wait_lock(),
            webhook,
            column,
            crate::webhook::WebhookType::Status,
        ) && result == target
        {
            return Some(result);
        }
    }
}

pub async fn check_for_tag_value_loop(
    service: &Arc<wesad::service::ServiceInner>,
    webhook: &str,
    tag: &str,
) -> Option<String> {
    loop {
        // At the start of the loop instead of the end to both give time for the
        // test scenario to populate the db, and, to simplify breaking logic
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        if let Some(result) = read::tag_value(&service.wait_lock(), webhook, tag) {
            return Some(result);
        }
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
pub fn insert_test_webhook_with_mock_url(service: &Arc<wesad::service::ServiceInner>, port: &u16) {
    let webhook_url = format!("http://127.0.0.1:{}/webhooks/rick/astley", port);
    println!("{webhook_url}");
    let query = format!(
        "
    INSERT INTO {}
        (
            {}, 
            {}, 
            {},
            {}, 
            {}, 
            {}, 
            {}, 
            {}
        ) 
            VALUES ('astley', '{webhook_url}', 'status', ':test:', 1000, 0, 0, 0)",
        Tables::Webhooks,
        WebhookColumns::Webhook,
        WebhookColumns::Url,
        WebhookColumns::Type,
        WebhookColumns::Path,
        WebhookColumns::Period,
        WebhookColumns::Orhpaned,
        WebhookColumns::Last,
        WebhookColumns::MessageId,
    );

    // Acquire the lock on the shared db connection
    let guard = service.wait_lock();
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
pub fn insert_test_webhook_no_url(service: &Arc<wesad::service::ServiceInner>) {
    let query = format!(
        "
    INSERT INTO {}
        (
            {}, 
            {}, 
            {},
            {}, 
            {}, 
            {}, 
            {}, 
            {}
        ) 
            VALUES ('astley', ':test:', 'status', ':test:', 1000, 0, 0, 0)",
        Tables::Webhooks,
        WebhookColumns::Webhook,
        WebhookColumns::Url,
        WebhookColumns::Type,
        WebhookColumns::Path,
        WebhookColumns::Period,
        WebhookColumns::Orhpaned,
        WebhookColumns::Last,
        WebhookColumns::MessageId,
    );

    // Acquire the lock on the shared db connection
    let guard = service.wait_lock();
    let connection = guard.get_connection();

    let mut statement = connection.prepare(query).unwrap();
    statement.next().unwrap();
}

/// Inserts the following test data into the provided WeSAD ServiceInner:
///   Webhook: `astley`
///       Tag: `never`
///     Value: `0`
pub fn insert_test_tags(service: &Arc<wesad::service::ServiceInner>) {
    let query = format!(
        "
    INSERT INTO {}
    (
        {},
        {},
        {},
        {}
    )
    VALUES
        ('astley', 'never', 'gonna give you up', 0)
    ",
        Tables::Tags,
        TagColumns::Webhook,
        TagColumns::Tag,
        TagColumns::Value,
        TagColumns::Orphaned
    );

    let guard = service.wait_lock();
    let connection = guard.get_connection();
    let mut statement = connection.prepare(query).unwrap();
    statement.next().unwrap();
}
