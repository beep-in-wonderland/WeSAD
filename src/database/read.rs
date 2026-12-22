use crate::HashMap;
use crate::errors::Error::DatabaseErr;
use crate::webhook;

use super::*;

/// Fetches the first entry of `column` for the given `webhook` inside the webhooks database table.
///
/// Returns `None` if a matching entry could not be found.
pub fn webhook_column(
    session: &Session,
    webhook: &str,
    column: &WebhookColumns,
    webhook_type: webhook::WebhookType,
) -> Option<String> {
    let query = format!(
        "SELECT {column} FROM {TAB_WEBHOOKS} WHERE {COL_WEBHOOK_NAME} = :webhook AND {COL_WEBHOOK_TYPE} = '{webhook_type}' LIMIT 1"
    );

    let mut statement = session.connection.prepare(query).unwrap();

    statement
        .bind((":webhook", webhook))
        .expect("Static case, parsed input");

    match collect_column_results(&mut statement, 1) {
        Ok(ref mut v) => {
            if v.is_empty() {
                None
            } else {
                Some(std::mem::take(&mut v[0]))
            }
        }
        Err(_) => {
            warn!("Failed to read column data from webhook: '{webhook}' - '{column}'");

            None
        }
    }
}

pub fn tag_value(session: &Session, webhook: &str, tag: &str) -> Option<String> {
    let query = format!(
        "SELECT 
            {COL_WEBHOOK_TAG_VALUE} 
        FROM 
            {TAB_TAGS} 
        WHERE 
            {COL_WEBHOOK_NAME} = :webhook
        AND
            {COL_WEBHOOK_TAG} = :tag"
    );

    let mut statement = session.get_connection().prepare(query).unwrap();

    statement
        .bind((":webhook", webhook))
        .expect("Simple string slice");
    statement.bind((":tag", tag)).expect("Simple string slice");

    match collect_column_results(&mut statement, 1) {
        Ok(ref mut v) => {
            if v.is_empty() {
                None
            } else {
                Some(std::mem::take(&mut v[0]))
            }
        }
        Err(_) => {
            warn!("Failed to read column data from webhook: '{webhook}' - '{tag}'");

            None
        }
    }
}

fn collect_column_results<'a>(
    statement: &mut sqlite::Statement<'a>,
    num_results: usize,
) -> Result<Vec<String>, errors::Error> {
    let mut results: Vec<String> = Vec::new();

    loop {
        let state = statement.next();

        match state {
            Ok(sqlite::State::Row) => {
                let s = statement
                    .read::<String, usize>(0)
                    .expect("Row should exist");
                results.push(s);

                if results.len() >= num_results {
                    return Ok(results);
                }
            }
            Ok(sqlite::State::Done) => {
                break;
            }
            Err(_) => {
                return Err(DatabaseErr(
                    "An unexpected error occurred in collect_column_results".to_string(),
                ));
            }
        };
    }

    Ok(results)
}

pub fn tag_id_by_name(session: &Session, webhook: &str, tag: &str) -> Option<usize> {
    let query = format!(
        "SELECT id FROM {TAB_TAGS} WHERE {COL_WEBHOOK_NAME}=:webhook AND {COL_WEBHOOK_TAG}=:tag LIMIT 1"
    );
    let mut statement = session
        .connection
        .prepare(query)
        .expect("Static known case");

    statement
        .bind((":webhook", webhook))
        .expect("Static case, parsed input");
    statement
        .bind((":tag", tag))
        .expect("Static case, parsed input");

    let state = statement.next();

    match state {
        Ok(sqlite::State::Row) => statement.read::<String, usize>(0).map_or(None, |s| {
            Some(s.parse::<usize>().expect("id are schema-assigned integers"))
        }),
        Err(e) => {
            warn!("Failed to fetch data for webhook {webhook}. Error {e}");
            None
        }
        _ => {
            info!("Webhook not found in database: {webhook}");
            None
        }
    }
}

pub fn all_tags_by_webhook_name(
    session: &Session,
    name: &str,
) -> Result<HashMap<String, String>, errors::Error> {
    let mut result: HashMap<String, String> = HashMap::new();

    let query = format!(
        "SELECT {COL_WEBHOOK_TAG}, {COL_WEBHOOK_TAG_VALUE} FROM {TAB_TAGS} WHERE {COL_WEBHOOK_NAME}=?"
    );
    let mut statement = session.connection.prepare(query).unwrap();

    statement.bind((1, name)).unwrap();

    while let sqlite::State::Row = statement.next()? {
        let k = statement.read::<String, usize>(0)?;
        let v = statement.read::<String, usize>(1)?;

        result.insert(k, v);
    }

    Ok(result)
}

pub fn status_webhooks(session: &Session) -> Result<Vec<webhook::StatusDescriptor>, errors::Error> {
    let mut result = Vec::new();
    let query: String = format!(
        "
        SELECT
            {COL_WEBHOOK_NAME},
            {COL_WEBHOOK_URL},
            {COL_PATH},
            {COL_WEBHOOK_TYPE},
            {COL_PERIOD},
            {COL_LAST},
            {COL_MESSAGE_ID}
        FROM
            {TAB_WEBHOOKS}
        WHERE
            {COL_WEBHOOK_TYPE} = 'status'
        AND
            {COL_WEBHOOK_URL} != ':test:'
        ORDER BY
            {COL_LAST}
        ASC;
        "
    );

    let mut statement = session.connection.prepare(query)?;

    while let sqlite::State::Row = statement.next()? {
        let name = statement.read::<String, _>(COL_WEBHOOK_NAME)?;
        let url = statement.read::<String, _>(COL_WEBHOOK_URL)?;
        let path = statement.read::<String, _>(COL_PATH)?;

        let period = statement.read::<i64, _>(COL_PERIOD)?;
        let last = statement.read::<String, _>(COL_LAST)?;
        let msg_id = statement.read::<String, _>(COL_MESSAGE_ID)?;

        let last_i64 = last.parse::<i64>().expect(errors::WEBHOOK_LAST);

        result.push(webhook::StatusDescriptor::new(
            name,
            url,
            path,
            period.into(),
            Some(last_i64),
            Some(msg_id),
        ))
    }

    Ok(result)
}

pub fn alert_webhook(
    session: &Session,
    name: &str,
) -> Result<webhook::AlertDescriptor, errors::Error> {
    let query: String = format!(
        "
        SELECT
            {COL_WEBHOOK_NAME},
            {COL_WEBHOOK_URL},
            {COL_PATH}
        FROM
            {TAB_WEBHOOKS}
        WHERE
            {COL_WEBHOOK_TYPE} = 'alert'
            AND {COL_WEBHOOK_NAME} = :name
        ORDER BY
            {COL_LAST}
        ASC;
        "
    );

    let mut statement = session.connection.prepare(query)?;
    statement.bind((":name", name))?;
    statement.next().expect("Single execution query");

    let name = statement.read::<String, _>(COL_WEBHOOK_NAME)?;
    let url = statement.read::<String, _>(COL_WEBHOOK_URL)?;
    let path = statement.read::<String, _>(COL_PATH)?;

    Ok(webhook::AlertDescriptor::new(name, url, path))
}

// Debugging tool
pub(crate) fn print_all_tags(session: &Session) -> Result<(), errors::Error> {
    let query = format!(
        "
        SELECT
            {COL_WEBHOOK_NAME},
            {COL_WEBHOOK_TAG},
            {COL_WEBHOOK_TAG_VALUE},
            {COL_ORPHANED}
        FROM
            {TAB_TAGS};
        "
    );

    let mut statement = session.connection.prepare(query)?;

    while let sqlite::State::Row = statement.next()? {
        let webhook = statement.read::<String, _>(COL_WEBHOOK_NAME)?;
        let tag = statement.read::<String, _>(COL_WEBHOOK_TAG)?;
        let value = statement.read::<String, _>(COL_WEBHOOK_TAG_VALUE)?;
        let orphan = statement.read::<String, _>(COL_ORPHANED)?;

        debug!("{} - {} - {} - {}", webhook, tag, value, orphan);
    }

    Ok(())
}

#[cfg(test)]
pub mod test {

    #[test]
    fn read_webhook_by_name() {
        // Assemble
        let server = crate::tests::utils::start_wesad_with_test_db(None);
        crate::tests::database::insert_test_webhook_no_url(server.get_inner());

        // Execute
        let guard = server.get_inner().wait_lock();
        let id = super::webhook_column(
            &guard,
            "astley",
            &super::WebhookColumns::Id,
            crate::webhook::WebhookType::Status,
        )
        .unwrap();

        // Assert
        assert_eq!(id, "1");
    }

    #[test]
    fn read_webhook_by_name_not_in_table() {
        // Assemble
        let server = crate::tests::utils::start_wesad_with_test_db(None);
        crate::tests::database::insert_test_webhook_no_url(server.get_inner());

        // Execute
        let guard = server.get_inner().wait_lock();
        let id = super::webhook_column(
            &guard,
            "caine",
            &super::WebhookColumns::Id,
            crate::webhook::WebhookType::Status,
        );
        // Assert
        assert!(id.is_none());
    }

    #[test]
    fn read_tag_id_by_name() {
        // Assemble
        let server = crate::tests::utils::start_wesad_with_test_db(None);
        crate::tests::database::insert_test_tags(server.get_inner());

        // Execute
        let guard = server.get_inner().wait_lock();
        let id = super::tag_id_by_name(&guard, "astley", "never").unwrap();

        // Assert
        assert_eq!(id, 1);
    }

    #[test]
    fn read_tag_id_by_name_not_in_table() {
        // Assemble
        let server = crate::tests::utils::start_wesad_with_test_db(None);
        crate::tests::database::insert_test_tags(server.get_inner());

        // Execute
        let guard = server.get_inner().wait_lock();
        let result = super::tag_id_by_name(&guard, "meow", "book");

        // Assert
        assert!(result.is_none());
    }

    #[test]
    fn read_tag_value() {
        // Assemble
        let server = crate::tests::utils::start_wesad_with_test_db(None);
        crate::tests::database::insert_test_tags(server.get_inner());

        // Execute
        let guard = server.get_inner().wait_lock();
        let result = super::tag_value(&guard, "astley", "never").unwrap();

        // Assert
        assert_eq!(result, "0");
    }
}
